mod grid;

use std::{rc::Rc, sync::Arc};

use gpui_kit::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, IntoElement, KeyDownEvent, ObjectFit,
    Render, RenderImage, Role, Subscription, Task, TestSupportExt as _, UniformListScrollHandle,
    WeakEntity, Window,
    component::{
        ActiveTheme as _, Disableable as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        input::{Input, InputEvent, InputState},
    },
    div, img,
    prelude::*,
    px,
};
use matrix_workspace_core::{AuthenticatedAccount, GifError, GifIntegration, GifPage, GifResult};

use super::{WorkspaceScreen, gif_preferences::GifSettings};
use crate::{
    design::tokens::{dimension, space},
    raster_image::{RasterImageError, decode_raster, render_raster, validate_gif},
};

struct GifPicker {
    screen: WeakEntity<WorkspaceScreen>,
    account: AuthenticatedAccount,
    room_id: String,
    service: Rc<dyn GifIntegration>,
    input: Entity<InputState>,
    results: Vec<GifResult>,
    selected: Option<usize>,
    grid_focus: FocusHandle,
    scroll: UniformListScrollHandle,
    _scope: Subscription,
    _settings: Subscription,
    _query: Subscription,
    search: Option<Task<()>>,
    download: Option<Task<()>>,
    displayed: Option<(String, Option<u32>)>,
    generation: u64,
    error: Option<GifError>,
    brand: Option<Arc<RenderImage>>,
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
                results: Vec::new(),
                selected: None,
                grid_focus: cx.focus_handle().tab_stop(true),
                scroll: UniformListScrollHandle::new(),
                _scope: scope,
                _settings: settings_changes,
                _query: query,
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
                .width(px(dimension::GIF_PICKER_WIDTH))
                .max_w(window.viewport_size().width - px(space::XL))
                .keyboard(false)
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
        if offset == 0 {
            self.generation = self.generation.wrapping_add(1);
            self.results.clear();
            self.selected = None;
            self.displayed = None;
            self.scroll = UniformListScrollHandle::new();
        }
        let generation = self.generation;
        self.search = None;
        self.error = None;
        let work = self.service.search(query.clone(), offset);
        self.search = Some(cx.spawn_in(window, async move |picker, cx| {
            let result = work.await;
            let _ = picker.update_in(cx, |picker, _, cx| {
                if picker.generation != generation {
                    return;
                }
                picker.search = None;
                match result {
                    Ok(GifPage {
                        results,
                        next_offset,
                    }) => {
                        picker.displayed = Some((query, next_offset.filter(|next| *next > offset)));
                        picker.results.extend(results);
                        if picker.selected.is_none() {
                            picker.selected =
                                picker.results.iter().position(|gif| gif.original.is_some());
                        }
                    }
                    Err(error) => picker.error = Some(error),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn load_more(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.search.is_some() || self.download.is_some() {
            return;
        }
        if let Some((query, next)) = &mut self.displayed
            && let Some(offset) = next.take()
        {
            // Consume the cursor before requesting it. An error is retried only
            // when the user explicitly submits a search again.
            let query = query.clone();
            self.begin_search(query, offset, window, cx);
        }
    }

    fn attach(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.download.is_some() {
            return;
        }
        let Some(gif) = self
            .results
            .get(index)
            .filter(|gif| gif.original.is_some())
            .cloned()
        else {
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
                            validate_gif(&bytes).map_err(|error| match error {
                                RasterImageError::TooLarge => GifError::TooLarge,
                                _ => GifError::InvalidGif,
                            })?;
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
        self.results.clear();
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
        let has_results = !self.results.is_empty();
        let can_attach = self
            .selected
            .and_then(|index| self.results.get(index))
            .is_some_and(|gif| gif.original.is_some());
        let status = self.error.map(error_copy).or_else(|| {
            if self.search.is_some() && !has_results {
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
            .on_key_down(cx.listener(|picker, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    window.prevent_default();
                    cx.stop_propagation();
                    picker.close(window, cx);
                    window.close_dialog(cx);
                }
            }))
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
            .when(has_results, |dialog| dialog.child(self.grid(window, cx)))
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
                    .when(has_results && self.search.is_some(), |footer| {
                        footer.child(
                            div()
                                .id("gif-next-page-status")
                                .role(Role::Status)
                                .child("Loading GIFs…"),
                        )
                    })
                    .child(
                        div().flex().items_center().gap(px(space::SM)).child(
                            Button::new("gif-picker-attach")
                                .primary()
                                .label(if downloading {
                                    "Downloading GIF…"
                                } else {
                                    "Attach GIF"
                                })
                                .disabled(downloading || !can_attach)
                                .on_click(cx.listener(|picker, _, window, cx| {
                                    if let Some(index) = picker.selected {
                                        picker.attach(index, window, cx);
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
        GifError::PreferencesUnavailable => "The local GIPHY preferences could not be read.",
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
