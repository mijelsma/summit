use std::rc::Rc;

use gpui_kit::{
    Anchor, Context, IntoElement, Render, Subscription, Task, Window,
    component::{
        button::Button,
        menu::{DropdownMenu as _, PopupMenuItem},
    },
};
use matrix_workspace_core::{AppearancePreference, AppearancePreferenceStore};

use crate::design::{apply_appearance, observe_system_theme};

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
        let selected = self.preference;
        let pending = self.pending.is_some();
        let settings = cx.weak_entity();
        Button::new("workspace-appearance")
            .compact()
            .label(if self.save_failed {
                format!("{} · Not saved", label(selected))
            } else {
                label(selected).to_owned()
            })
            .accessibility_label(if self.save_failed {
                format!("Appearance: {}. Could not save preference", label(selected))
            } else {
                format!("Appearance: {}", label(selected))
            })
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                AppearancePreference::OPTIONS.into_iter().fold(
                    menu.accessibility_label("Appearance"),
                    |menu, option| {
                        let settings = settings.clone();
                        menu.item(
                            PopupMenuItem::new(label(option))
                                .checked(option == selected)
                                .disabled(pending)
                                .on_click(move |_, window, cx| {
                                    let _ = settings.update(cx, |settings, cx| {
                                        settings.select(option, window, cx);
                                    });
                                }),
                        )
                    },
                )
            })
    }
}

fn label(preference: AppearancePreference) -> &'static str {
    match preference {
        AppearancePreference::System => "System",
        AppearancePreference::Light => "Light",
        AppearancePreference::Dark => "Dark",
    }
}
