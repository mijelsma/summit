use std::rc::Rc;

use gpui_kit::{Context, Task};
use matrix_workspace_core::{NavigationPreferenceStore, NavigationPreferences};

#[derive(Default)]
pub(crate) struct NavigationSettings {
    pub(crate) preferences: NavigationPreferences,
    pub(crate) save_failed: bool,
    store: Option<Rc<dyn NavigationPreferenceStore>>,
    operation: Option<Task<()>>,
}

impl NavigationSettings {
    pub(crate) fn restore(
        &mut self,
        store: Rc<dyn NavigationPreferenceStore>,
        cx: &mut Context<Self>,
    ) {
        let load = store.load_navigation();
        self.store = Some(store);
        self.operation = Some(cx.spawn(async move |entity, cx| {
            let preferences = load.await;
            let _ = entity.update(cx, |settings, cx| {
                settings.preferences = preferences;
                settings.operation = None;
                cx.notify();
            });
        }));
    }

    pub(crate) fn is_busy(&self) -> bool {
        self.operation.is_some()
    }

    pub(crate) fn change(
        &mut self,
        edit: impl FnOnce(&mut NavigationPreferences),
        cx: &mut Context<Self>,
    ) {
        // Serialize the initial restore and writes so an older value cannot
        // replace a newer order when these operations complete out of turn.
        if self.is_busy() {
            return;
        }
        let mut next = self.preferences;
        edit(&mut next);
        if next == self.preferences && !self.save_failed {
            return;
        }
        self.preferences = next;
        self.save_failed = false;
        if let Some(store) = &self.store {
            let save = store.save_navigation(next);
            self.operation = Some(cx.spawn(async move |entity, cx| {
                let saved = save.await;
                let _ = entity.update(cx, |settings, cx| {
                    settings.operation = None;
                    settings.save_failed = !saved;
                    cx.notify();
                });
            }));
        }
        cx.notify();
    }
}
