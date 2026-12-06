use matrix_workspace_core::{
    AppearancePreference, AppearancePreferenceStore, AppearanceStorageFuture,
    AppearanceStorageUnavailable, NavigationPreferenceFuture, NavigationPreferenceStore,
    NavigationPreferences,
};

use crate::browser_storage::local_storage;

pub(crate) struct WorkspacePreferencesStore;

impl WorkspacePreferencesStore {
    pub(crate) fn new(_: &gpui_kit::App) -> Self {
        Self
    }
}

impl AppearancePreferenceStore for WorkspacePreferencesStore {
    fn load(&self) -> AppearanceStorageFuture<AppearancePreference> {
        Box::pin(async {
            let value = local_storage()
                .ok_or(AppearanceStorageUnavailable)?
                .get_item(STORAGE_KEY)
                .map_err(|_| AppearanceStorageUnavailable)?;
            Ok(AppearancePreference::from_storage(value.as_deref()))
        })
    }

    fn save(&self, preference: AppearancePreference) -> AppearanceStorageFuture<()> {
        Box::pin(async move {
            local_storage()
                .ok_or(AppearanceStorageUnavailable)?
                .set_item(STORAGE_KEY, preference.storage_value())
                .map_err(|_| AppearanceStorageUnavailable)
        })
    }
}

impl NavigationPreferenceStore for WorkspacePreferencesStore {
    fn load_navigation(&self) -> NavigationPreferenceFuture<NavigationPreferences> {
        Box::pin(async {
            let value =
                local_storage().and_then(|storage| storage.get_item(NAVIGATION_KEY).ok().flatten());
            NavigationPreferences::from_storage(value.as_deref())
        })
    }

    fn save_navigation(
        &self,
        preferences: NavigationPreferences,
    ) -> NavigationPreferenceFuture<bool> {
        Box::pin(async move {
            local_storage().is_some_and(|storage| {
                storage
                    .set_item(NAVIGATION_KEY, &preferences.storage_value())
                    .is_ok()
            })
        })
    }
}

const NAVIGATION_KEY: &str = "matrix-workspace-client.navigation";

const STORAGE_KEY: &str = "matrix-workspace-client.appearance";
