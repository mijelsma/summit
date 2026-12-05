use std::{rc::Rc, sync::Arc};

use gpui_kit::{
    AnyElement, App, Context, Entity, Focusable, IntoElement, ObjectFit, Render, RenderImage,
    RenderOnce, Role, SharedString, Subscription, Task, TestSupportExt as _, WeakEntity, Window,
    component::{
        ActiveTheme as _, Disableable as _, IndexPath, WindowExt as _,
        button::{Button, ButtonVariants as _},
        input::{Input, InputEvent, InputState},
        list::{List, ListDelegate, ListEvent, ListItem, ListState},
    },
    div, img,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{AuthenticatedAccount, GifError, GifIntegration, GifPage, GifResult};

use super::{WorkspaceScreen, gif_preferences::GifSettings};
use crate::{
    design::tokens::{color, space, typography},
    open_external_url::open_external_url,
    raster_image::{AttachmentImage, decode_raster, render_raster, validate_gif},
};

struct GifPicker {
    screen: WeakEntity<WorkspaceScreen>,
    account: AuthenticatedAccount,
    room_id: String,
    service: Rc<dyn GifIntegration>,
    input: Entity<InputState>,
    list: Entity<ListState<GifResults>>,
    _scope: Subscription,
    _settings: Subscription,
    _query: Subscription,
    _events: Subscription,
    search: Option<Task<()>>,
    download: Option<Task<()>>,
    displayed: Option<(String, Option<u32>)>,
    generation: u64,
    error: Option<GifError>,
    brand: Option<Arc<RenderImage>>,
}

struct GifResults {
    service: Rc<dyn GifIntegration>,
    entries: Vec<GifResult>,
    generation: u64,
}

impl WorkspaceScreen {
    pub(super) fn gif_picker_trigger(
        &self,
        account: &AuthenticatedAccount,
        room_id: &str,
        can_choose: bool,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let settings = self.gif_settings.as_ref()?.clone();
        if !settings.read(cx).available() {
            return None;
        }
        let account = account.clone();
        let room_id = room_id.to_owned();
        Some(
            Button::new("composer-gif-picker")
                .ghost()
                .compact()
                .label("GIF")
                .accessibility_label("Find a GIF")
                .tooltip("Find a GIF")
                .disabled(!can_choose)
                .on_click(cx.listener(move |screen, _, window, cx| {
                    if settings.read(cx).available()
                        && screen.is_selected_conversation(&account, &room_id, cx)
                        && screen
                            .current_live_rooms(cx)
                            .is_some_and(|live| live.attachments.can_choose())
                        && !window.has_active_dialog(cx)
                    {
                        GifPicker::open(
                            cx.entity(),
                            settings.clone(),
                            account.clone(),
                            room_id.clone(),
                            window,
                            cx,
                        );
                    }
                }))
                .into_any_element(),
        )
    }
}

impl GifPicker {
    fn open(
        screen: Entity<WorkspaceScreen>,
        settings: Entity<GifSettings>,
        account: AuthenticatedAccount,
        room_id: String,
        window: &mut Window,
        cx: &mut App,
    ) {
        let service = settings.read(cx).service();
        let logo_bytes = if cx.theme().is_dark() {
            include_bytes!("../../assets/giphy/powered-by-giphy-white.png").as_slice()
        } else {
            include_bytes!("../../assets/giphy/powered-by-giphy-black.png").as_slice()
        };
        let form = cx.new(|cx: &mut Context<Self>| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder("Search GIPHY"));
            let list = cx.new(|cx| {
                ListState::new(
                    GifResults {
                        service: service.clone(),
                        entries: Vec::new(),
                        generation: 0,
                    },
                    window,
                    cx,
                )
            });
            let events =
                cx.subscribe_in(&list, window, |picker, _, event, window, cx| match event {
                    ListEvent::Confirm(index) => picker.attach(index.row, window, cx),
                    ListEvent::Cancel => window.close_dialog(cx),
                    ListEvent::Select(_) => cx.notify(),
                });
            let query =
                cx.subscribe_in(&input, window, |picker, _, event, window, cx| match event {
                    InputEvent::PressEnter { .. } => picker.submit_query(window, cx),
                    InputEvent::Change => cx.notify(),
                    _ => {}
                });
            let scope = cx.observe_in(&screen, window, |picker, screen, window, cx| {
                if !screen
                    .read(cx)
                    .is_selected_conversation(&picker.account, &picker.room_id, cx)
                {
                    window.close_dialog(cx);
                }
            });
            let settings_changes =
                cx.observe_in(&settings, window, |_: &mut Self, settings, window, cx| {
                    if !settings.read(cx).available() {
                        window.close_dialog(cx);
                    }
                });
            Self {
                screen: screen.downgrade(),
                account,
                room_id,
                service,
                input,
                list,
                _scope: scope,
                _settings: settings_changes,
                _query: query,
                _events: events,
                search: None,
                download: None,
                displayed: None,
                generation: 0,
                error: None,
                brand: decode_raster(logo_bytes).ok().map(render_raster),
            }
        });
        let focus = form.read(cx).input.read(cx).focus_handle(cx);
        window.open_dialog(cx, move |dialog, window, _| {
            let closing = form.clone();
            dialog
                .title("Find a GIF")
                .width(px(490.))
                .max_w(window.viewport_size().width - px(space::XL))
                .on_ok(|_, _, _| false)
                .on_close(move |_, window, cx| {
                    closing.update(cx, |picker, cx| picker.close(window, cx))
                })
                .child(form.clone())
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
    }

    fn submit_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.input.read(cx).value().to_string();
        if !query.trim().is_empty() {
            self.begin_search(query, 0, window, cx);
        }
    }

    fn begin_search(
        &mut self,
        query: String,
        offset: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.download.is_some() {
            return;
        }
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        self.search = None;
        self.error = None;
        self.displayed = None;
        self.set_results(Vec::new(), window, cx);
        let work = self.service.search(query.clone(), offset);
        self.search = Some(cx.spawn_in(window, async move |picker, cx| {
            let result = work.await;
            let _ = picker.update_in(cx, |picker, window, cx| {
                if picker.generation != generation {
                    return;
                }
                picker.search = None;
                match result {
                    Ok(GifPage {
                        results,
                        next_offset,
                    }) => {
                        picker.displayed = Some((query, next_offset));
                        picker.set_results(results, window, cx);
                    }
                    Err(error) => picker.error = Some(error),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn set_results(&self, results: Vec<GifResult>, window: &mut Window, cx: &mut Context<Self>) {
        self.list.update(cx, |list, cx| {
            let first = (!results.is_empty()).then_some(IndexPath::default());
            list.delegate_mut().entries = results;
            list.delegate_mut().generation = self.generation;
            list.set_selected_index(first, window, cx);
            cx.notify();
        });
    }

    fn attach(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.search.is_some() || self.download.is_some() {
            return;
        }
        let Some(gif) = self.list.read(cx).delegate().entries.get(index).cloned() else {
            return;
        };
        let file_name = gif_filename(&gif.title);
        let work = self.service.download(gif);
        self.error = None;
        let background = cx.background_executor().clone();
        self.download = Some(cx.spawn_in(window, async move |picker, cx| {
            let prepared = match work.await {
                Ok(bytes) => {
                    background
                        .spawn(async move {
                            validate_gif(&bytes).map_err(|_| GifError::InvalidGif)?;
                            Ok(bytes)
                        })
                        .await
                }
                Err(error) => Err(error),
            };
            let _ = picker.update_in(cx, |picker, window, cx| {
                picker.download = None;
                match prepared {
                    Ok(bytes) => {
                        let staged = picker
                            .screen
                            .update(cx, |screen, cx| {
                                screen.stage_composer_attachment(
                                    &picker.account,
                                    &picker.room_id,
                                    &file_name,
                                    bytes,
                                    cx,
                                )
                            })
                            .unwrap_or(false);
                        if staged {
                            window.close_dialog(cx);
                        } else {
                            picker.error = Some(GifError::Disabled);
                        }
                    }
                    Err(error) => picker.error = Some(error),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.generation = self.generation.wrapping_add(1);
        self.search = None;
        self.download = None;
        self.set_results(Vec::new(), window, cx);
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
        let downloading = self.download.is_some();
        let list = self.list.read(cx);
        let has_results = !list.delegate().entries.is_empty();
        let can_attach = list
            .selected_index()
            .and_then(|index| list.delegate().entries.get(index.row))
            .is_some_and(|gif| gif.original.is_some());
        let next = self
            .displayed
            .as_ref()
            .and_then(|(query, offset)| offset.map(|offset| (query.clone(), offset)));
        let status = self.error.map(error_copy).or_else(|| {
            if self.search.is_some() {
                Some("Searching GIPHY…")
            } else if self.displayed.is_some() && !has_results {
                Some("No matching GIFs")
            } else {
                None
            }
        });
        div()
            .id("gif-picker")
            .test_support()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .min_w_0()
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .gap(px(space::SM))
                    .items_center()
                    .child(
                        div().min_w_0().flex_1().child(
                            Input::new(&self.input)
                                .disabled(downloading)
                                .aria_label("Search GIPHY"),
                        ),
                    )
                    .child(
                        Button::new("search-giphy")
                            .secondary()
                            .label("Search")
                            .disabled(downloading || self.input.read(cx).value().trim().is_empty())
                            .on_click(
                                cx.listener(|picker, _, window, cx| {
                                    picker.submit_query(window, cx)
                                }),
                            ),
                    ),
            )
            .children(status.map(|message| {
                div()
                    .id("gif-picker-status")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(message)
                    .child(message)
            }))
            .when(has_results, |dialog| {
                dialog.child(List::new(&self.list).max_h(window.viewport_size().height * 0.44))
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .items_center()
                    .gap(px(space::SM))
                    .child(
                        div()
                            .id("giphy-attribution")
                            .role(Role::Image)
                            .aria_label("Powered by GIPHY")
                            .when_some(self.brand.clone(), |brand, image| {
                                brand.child(
                                    img(image)
                                        .w(px(100.))
                                        .h(px(36.))
                                        .object_fit(ObjectFit::Contain),
                                )
                            })
                            .when(self.brand.is_none(), |brand| {
                                brand.child("Powered by GIPHY")
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(space::SM))
                            .children(next.map(|(query, offset)| {
                                Button::new("more-giphy-results")
                                    .ghost()
                                    .label("More results")
                                    .disabled(downloading)
                                    .on_click(cx.listener(move |picker, _, window, cx| {
                                        picker.begin_search(query.clone(), offset, window, cx)
                                    }))
                            }))
                            .child(
                                Button::new("gif-picker-attach")
                                    .primary()
                                    .label(if downloading {
                                        "Downloading GIF…"
                                    } else {
                                        "Attach GIF"
                                    })
                                    .disabled(downloading || !can_attach)
                                    .on_click(cx.listener(|picker, _, window, cx| {
                                        let selected = picker.list.read(cx).selected_index();
                                        if let Some(selected) = selected {
                                            picker.attach(selected.row, window, cx);
                                        }
                                    })),
                            ),
                    ),
            )
    }
}

fn error_copy(error: GifError) -> &'static str {
    match error {
        GifError::Disabled => "GIPHY is disabled or this conversation can no longer accept a GIF.",
        GifError::InvalidKey => "GIPHY rejected the API key. Check it in Preferences.",
        GifError::RateLimited => "GIPHY is limiting requests. Try again later.",
        GifError::Connection => "GIPHY could not be reached. Check your connection and try again.",
        GifError::InvalidQuery => "Enter search terms up to 50 characters.",
        GifError::InvalidGif => "This GIF could not be opened. Choose another GIF.",
        GifError::TooLarge => "This GIF is too large to attach.",
        GifError::PreferencesUnavailable => "The local GIPHY settings could not be read.",
    }
}

fn gif_filename(title: &str) -> String {
    let name: String = title
        .chars()
        .filter(|character| character.is_alphanumeric() || matches!(character, ' ' | '-' | '_'))
        .take(64)
        .collect();
    let name = name.trim();
    format!("{}.gif", if name.is_empty() { "reaction" } else { name })
}

impl ListDelegate for GifResults {
    type Item = ListItem;

    fn items_count(&self, _: usize, _: &App) -> usize {
        self.entries.len()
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
        let item = self.entries.get(index.row)?;
        let palette = color::for_dark_mode(cx.theme().is_dark());
        Some(
            ListItem::new(("gif-result", index.row))
                .h(px(72.))
                .accessibility_label(item.title.clone())
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(space::MD))
                        .child(GifPreview {
                            key: format!(
                                "giphy-preview-{}-{}-{}",
                                cx.entity_id(),
                                self.generation,
                                index.row
                            )
                            .into(),
                            item: item.clone(),
                            service: self.service.clone(),
                        })
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .child(div().truncate().child(item.title.clone()))
                                .children(item.credit.clone().map(|name| {
                                    div()
                                        .truncate()
                                        .text_size(px(typography::META))
                                        .text_color(rgb(palette.text_muted))
                                        .child(name)
                                })),
                        )
                        .children(item.source.as_ref().map(|url| {
                            let url = url.to_string();
                            Button::new(("gif-source", index.row))
                                .compact()
                                .ghost()
                                .label("Source")
                                .on_click(move |_, _, cx| open_external_url(&url, cx))
                        })),
                ),
        )
    }
}

#[derive(IntoElement)]
struct GifPreview {
    key: SharedString,
    item: GifResult,
    service: Rc<dyn GifIntegration>,
}

enum Preview {
    Loading { _task: Task<()> },
    Ready(Arc<RenderImage>),
    Failed,
}

impl RenderOnce for GifPreview {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let image_id = self.key.clone();
        let state = window.use_keyed_state(self.key, cx, move |window, cx| {
            cx.on_release_in(window, |preview, window, cx| {
                if let Preview::Ready(image) = preview {
                    cx.drop_image(image.clone(), Some(window));
                }
            })
            .detach();
            if self.item.preview.is_none() {
                return Preview::Failed;
            }
            let work = self.service.preview(self.item);
            let background = cx.background_executor().clone();
            let task = cx.spawn_in(window, async move |preview, cx| {
                let image = match work.await {
                    Ok(bytes) => {
                        background
                            .spawn(async move { AttachmentImage::Thumbnail.decode(&bytes).ok() })
                            .await
                    }
                    Err(_) => None,
                };
                let _ = preview.update_in(cx, |preview, _, cx| {
                    *preview = image.map_or(Preview::Failed, Preview::Ready);
                    cx.notify();
                });
            });
            Preview::Loading { _task: task }
        });
        let frame = div()
            .w(px(98.))
            .h(px(60.))
            .flex_shrink_0()
            .rounded_sm()
            .overflow_hidden();
        match state.read(cx) {
            Preview::Ready(image) => frame.child(
                img(image.clone())
                    .id(image_id)
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            ),
            Preview::Loading { .. } => frame,
            Preview::Failed => frame
                .flex()
                .items_center()
                .text_size(px(typography::META))
                .child("Preview unavailable"),
        }
    }
}
