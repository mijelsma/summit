use std::rc::Rc;

use gpui_kit::{
    App, Context, Entity, FontWeight, IntoElement, Render, Role, Subscription, Task,
    TestSupportExt as _, Window,
    component::{
        ActiveTheme as _, Disableable as _,
        button::{Button, ButtonVariants as _},
        input::{Input, InputEvent, InputState},
        switch::Switch,
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{
    GifError, GifFuture, GifIntegration, GifPreferenceChange, GifPreferences,
};

use crate::design::tokens::{color, dimension, space, typography};

const OPT_IN: &str = "Online GIFs zoeken via GIPHY";
const API_KEY: &str = "GIPHY API-sleutel";
const PRIVACY: &str = "Bij zoeken en laden van previews ontvangt GIPHY je IP-adres en zoekopdrachten. Je chatberichten en Matrix-ID worden niet meegestuurd. Ontvangers laden de verstuurde GIF via Matrix.";

pub(super) struct GifSettings {
    service: Rc<dyn GifIntegration>,
    state: GifPreferences,
    pending: Option<Task<()>>,
    error: Option<GifError>,
}

impl GifSettings {
    pub(super) fn new(
        service: Rc<dyn GifIntegration>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut settings = Self {
            service,
            state: GifPreferences::default(),
            pending: None,
            error: None,
        };
        settings.read(window, cx);
        settings
    }

    pub(super) fn available(&self) -> bool {
        self.pending.is_none() && self.state.available()
    }

    pub(super) fn service(&self) -> Rc<dyn GifIntegration> {
        self.service.clone()
    }

    fn read(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.apply(self.service.preferences(), window, cx);
    }

    fn change(&mut self, change: GifPreferenceChange, window: &mut Window, cx: &mut Context<Self>) {
        self.apply(self.service.update(change), window, cx);
    }

    fn apply(
        &mut self,
        work: GifFuture<GifPreferences>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.pending.is_some() {
            return;
        }
        self.error = None;
        self.pending = Some(cx.spawn_in(window, async move |settings, cx| {
            let result = work.await;
            let _ = settings.update_in(cx, |settings, _, cx| {
                settings.pending = None;
                match result {
                    Ok(state) => settings.state = state,
                    Err(error) => settings.error = Some(error),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
}

pub(super) struct GifSettingsForm {
    settings: Entity<GifSettings>,
    input: Entity<InputState>,
    _settings: Subscription,
    _input: Subscription,
}

impl GifSettingsForm {
    pub(super) fn new(
        settings: Entity<GifSettings>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Voer je API-sleutel in")
                .masked(true)
        });
        let settings_changes = cx.observe(&settings, |_, _, cx| cx.notify());
        let input_changes = cx.subscribe_in(&input, window, |form, _, event, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                form.save_key(window, cx);
            }
            cx.notify();
        });
        Self {
            settings,
            input,
            _settings: settings_changes,
            _input: input_changes,
        }
    }

    fn save_key(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.read(cx).pending.is_some() {
            return;
        }
        let value = self.input.read(cx).value().to_string();
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.change(GifPreferenceChange::save_key(value), window, cx);
    }

    fn change(&self, change: GifPreferenceChange, window: &mut Window, cx: &mut App) {
        self.settings
            .update(cx, |settings, cx| settings.change(change, window, cx));
    }
}

impl Render for GifSettingsForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = self.settings.read(cx);
        let state = settings.state;
        let pending = settings.pending.is_some();
        let error = settings.error;
        let palette = color::for_dark_mode(cx.theme().is_dark());
        div()
            .id("gif-preferences")
            .test_support()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(space::MD))
            .child(div().font_weight(FontWeight::SEMIBOLD).child("GIFs"))
            .child(
                Switch::new("enable-online-gifs")
                    .checked(state.enabled)
                    .disabled(pending)
                    .color(rgb(palette.accent))
                    .label(OPT_IN)
                    .on_change(cx.listener(|form, enabled: &bool, window, cx| {
                        form.change(GifPreferenceChange::Enable(*enabled), window, cx);
                    })),
            )
            .child(
                div()
                    .text_size(px(typography::META))
                    .text_color(rgb(palette.text_muted))
                    .child(PRIVACY),
            )
            .child(
                div()
                    .mt(px(space::SM))
                    .border_t_1()
                    .border_color(rgb(palette.border))
                    .pt(px(space::LG))
                    .flex()
                    .flex_col()
                    .gap(px(space::SM))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(space::SM))
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(API_KEY))
                            .when(state.has_key, |heading| {
                                heading.child(
                                    div()
                                        .text_size(px(typography::META))
                                        .text_color(rgb(palette.success))
                                        .child("Opgeslagen"),
                                )
                            }),
                    )
                    .child(
                        div()
                            .w_full()
                            .max_w(px(dimension::PREFERENCES_FIELD_WIDTH))
                            .child(
                                Input::new(&self.input)
                                    .disabled(pending)
                                    .aria_label(API_KEY),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(space::SM))
                    .child(
                        Button::new("save-giphy-key")
                            .secondary()
                            .label(if state.has_key {
                                "Sleutel wijzigen"
                            } else {
                                "Sleutel opslaan"
                            })
                            .disabled(pending || self.input.read(cx).value().trim().is_empty())
                            .on_click(cx.listener(|form, _, window, cx| form.save_key(window, cx))),
                    )
                    .when(state.has_key, |actions| {
                        actions.child(
                            Button::new("remove-giphy-key")
                                .ghost()
                                .label("Sleutel verwijderen")
                                .disabled(pending)
                                .on_click(cx.listener(|form, _, window, cx| {
                                    form.input
                                        .update(cx, |input, cx| input.set_value("", window, cx));
                                    form.change(GifPreferenceChange::RemoveKey, window, cx);
                                })),
                        )
                    }),
            )
            .children(error.map(|error| {
                let message = if error == GifError::InvalidKey {
                    "Voer een geldige GIPHY API-sleutel in."
                } else {
                    "De lokale opslag voor de GIPHY-voorkeuren is niet beschikbaar."
                };
                div()
                    .id("gif-preferences-status")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(message)
                    .child(message)
            }))
    }
}
