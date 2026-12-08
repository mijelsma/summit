use matrix_workspace_core::{
    AppearancePreference, AppearancePreferenceStore, AppearanceStorageFuture,
    AppearanceStorageUnavailable, CallDevicePreferences, HomeUnreadDot, LocalPreferenceFuture,
    LocalPreferenceStore, NavigationPreferences, TypingIndicatorVisibility,
};

use crate::browser_storage::local_storage;

pub(crate) struct WorkspacePreferencesStore;

impl WorkspacePreferencesStore {
    pub(crate) fn new(_: &gpui_kit::App) -> Self {
        Self
    }

    fn load_value<T: 'static>(
        &self,
        key: &'static str,
        parse: fn(Option<&str>) -> T,
    ) -> LocalPreferenceFuture<T> {
        Box::pin(async move {
            let value = local_storage().and_then(|storage| storage.get_item(key).ok().flatten());
            parse(value.as_deref())
        })
    }

    fn save_value(
        &self,
        key: &'static str,
        value: impl AsRef<str> + 'static,
    ) -> LocalPreferenceFuture<bool> {
        Box::pin(async move {
            local_storage().is_some_and(|storage| storage.set_item(key, value.as_ref()).is_ok())
        })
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

impl LocalPreferenceStore<NavigationPreferences> for WorkspacePreferencesStore {
    fn load_local(&self) -> LocalPreferenceFuture<NavigationPreferences> {
        self.load_value(NAVIGATION_KEY, NavigationPreferences::from_storage)
    }

    fn save_local(&self, preferences: NavigationPreferences) -> LocalPreferenceFuture<bool> {
        self.save_value(NAVIGATION_KEY, preferences.storage_value())
    }
}

impl LocalPreferenceStore<TypingIndicatorVisibility> for WorkspacePreferencesStore {
    fn load_local(&self) -> LocalPreferenceFuture<TypingIndicatorVisibility> {
        self.load_value(
            TYPING_INDICATOR_KEY,
            TypingIndicatorVisibility::from_storage,
        )
    }

    fn save_local(&self, preference: TypingIndicatorVisibility) -> LocalPreferenceFuture<bool> {
        self.save_value(TYPING_INDICATOR_KEY, preference.storage_value())
    }
}

impl LocalPreferenceStore<HomeUnreadDot> for WorkspacePreferencesStore {
    fn load_local(&self) -> LocalPreferenceFuture<HomeUnreadDot> {
        self.load_value(HOME_UNREAD_DOT_KEY, HomeUnreadDot::from_storage)
    }

    fn save_local(&self, preference: HomeUnreadDot) -> LocalPreferenceFuture<bool> {
        self.save_value(HOME_UNREAD_DOT_KEY, preference.storage_value())
    }
}

const HOME_UNREAD_DOT_KEY: &str = "matrix-workspace-client.home-unread-dot";

const TYPING_INDICATOR_KEY: &str = "matrix-workspace-client.typing-indicator";

const NAVIGATION_KEY: &str = "matrix-workspace-client.navigation";

const STORAGE_KEY: &str = "matrix-workspace-client.appearance";

const CALL_DEVICES_KEY: &str = "matrix-workspace-client.call-devices";

impl LocalPreferenceStore<CallDevicePreferences> for WorkspacePreferencesStore {
    fn load_local(&self) -> LocalPreferenceFuture<CallDevicePreferences> {
        self.load_value(CALL_DEVICES_KEY, CallDevicePreferences::from_storage)
    }

    fn save_local(&self, preferences: CallDevicePreferences) -> LocalPreferenceFuture<bool> {
        self.save_value(CALL_DEVICES_KEY, preferences.storage_value())
    }
}
