use std::rc::Rc;

use gpui_kit::{Context, Task};
use matrix_workspace_core::LocalPreferenceStore;

#[derive(Default)]
pub(crate) struct LocalPreferenceSettings<T> {
    pub(crate) preferences: T,
    pub(crate) save_failed: bool,
    store: Option<Rc<dyn LocalPreferenceStore<T>>>,
    operation: Option<Task<()>>,
}

impl<T: Clone + PartialEq + 'static> LocalPreferenceSettings<T> {
    pub(crate) fn restore(
        &mut self,
        store: Rc<dyn LocalPreferenceStore<T>>,
        cx: &mut Context<Self>,
    ) {
        let load = store.load_local();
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

    pub(crate) fn change(&mut self, edit: impl FnOnce(&mut T), cx: &mut Context<Self>) {
        // Serialize the initial restore and writes so an older value cannot
        // replace a newer choice when these operations complete out of turn.
        if self.is_busy() {
            return;
        }
        let mut next = self.preferences.clone();
        edit(&mut next);
        if next == self.preferences && !self.save_failed {
            return;
        }
        self.preferences = next.clone();
        self.save_failed = false;
        if let Some(store) = &self.store {
            let save = store.save_local(next);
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
