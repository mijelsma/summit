use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, Render, Role, Subscription, Task, TestSupportExt as _, Window,
    assets::IconName,
    component::{ActiveTheme as _, Selectable as _, button::Button},
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{AppearancePreference, AppearancePreferenceStore};

use crate::design::{
    apply_appearance, observe_system_theme,
    tokens::{color, space, typography},
};

pub(crate) struct AppearanceSettings {
    preference: AppearancePreference,
    store: Rc<dyn AppearancePreferenceStore>,
    pending: Option<Task<()>>,
    save_failed: bool,
    _system_theme: Subscription,
}

impl AppearanceSettings {
    pub(crate) fn new(
        store: Rc<dyn AppearancePreferenceStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let preference = AppearancePreference::System;
        apply_appearance(preference, window, cx);
        let system_theme = observe_system_theme(window, cx, |view| view.preference);
        let load = store.load();
        let pending = cx.spawn_in(window, async move |settings, cx| {
            let preference = load.await.unwrap_or_default();
            let _ = settings.update_in(cx, |settings, window, cx| {
                settings.preference = preference;
                settings.pending = None;
                apply_appearance(preference, window, cx);
                cx.notify();
            });
        });

        Self {
            preference,
            store,
            pending: Some(pending),
            save_failed: false,
            _system_theme: system_theme,
        }
    }

    fn select(
        &mut self,
        preference: AppearancePreference,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // One operation in flight keeps a restore from overriding input and
        // saves from committing in the wrong order.
        if self.pending.is_some() || (preference == self.preference && !self.save_failed) {
            return;
        }
        self.preference = preference;
        self.save_failed = false;
        apply_appearance(preference, window, cx);
        let save = self.store.save(preference);
        self.pending = Some(cx.spawn_in(window, async move |settings, cx| {
            let outcome = save.await;
            let _ = settings.update_in(cx, |settings, _, cx| {
                settings.save_failed = outcome.is_err();
                settings.pending = None;
                cx.notify();
            });
        }));
        cx.notify();
    }
}

impl Render for AppearanceSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = color::for_dark_mode(cx.theme().is_dark());
        div()
            .id("workspace-appearance")
            .test_support()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .child(div().flex().flex_wrap().gap(px(space::SM)).children(
                AppearancePreference::OPTIONS.map(|option| {
                    let (id, label, icon) = match option {
                        AppearancePreference::Light => ("appearance-light", "Light", IconName::Sun),
                        AppearancePreference::Dark => ("appearance-dark", "Dark", IconName::Moon),
                        AppearancePreference::System => {
                            ("appearance-system", "System", IconName::Monitor)
                        }
                    };
                    Button::new(id)
                        .outline()
                        .flex_1()
                        .icon(icon)
                        .label(label)
                        .selected(self.preference == option)
                        .toggled(self.preference == option)
                        .on_click(cx.listener(move |settings, _, window, cx| {
                            settings.select(option, window, cx);
                        }))
                }),
            ))
            .children(self.save_failed.then(|| {
                div()
                    .id("appearance-save-failed")
                    .test_support()
                    .role(Role::Status)
                    .text_size(px(typography::META))
                    .text_color(rgb(palette.danger))
                    .child("Could not save your appearance. Select a color mode to retry.")
            }))
    }
}
