use crate::native_preference_file::{preferences_directory, read_value, write_value};
use gpui_kit::{App, BackgroundExecutor};
use matrix_workspace_core::{
    AppearancePreference, AppearancePreferenceStore, AppearanceStorageFuture,
    AppearanceStorageUnavailable, CallDevicePreferences, HomeUnreadDot, LocalPreferenceFuture,
    LocalPreferenceStore, NavigationPreferences, TypingIndicatorVisibility,
};
use std::path::{Path, PathBuf};

pub(crate) struct WorkspacePreferencesStore {
    config_directory: Option<PathBuf>,
    executor: BackgroundExecutor,
}

impl WorkspacePreferencesStore {
    pub(crate) fn new(cx: &App) -> Self {
        Self {
            config_directory: preferences_directory(),
            executor: cx.background_executor().clone(),
        }
    }

    fn run<T: Send + 'static>(
        &self,
        operation: impl FnOnce(&Path) -> std::io::Result<T> + Send + 'static,
    ) -> AppearanceStorageFuture<T> {
        let directory = self.config_directory.clone();
        let task = self.executor.spawn(async move {
            let directory = directory.as_deref().ok_or(AppearanceStorageUnavailable)?;
            operation(directory).map_err(|_| AppearanceStorageUnavailable)
        });
        Box::pin(task)
    }

    fn load_value<T: Default + Send + 'static>(
        &self,
        filename: &'static str,
        parse: fn(Option<&str>) -> T,
    ) -> LocalPreferenceFuture<T> {
        let load = self.run(move |directory| {
            let value = read_value(&directory.join(filename))?;
            Ok(parse(value.as_deref()))
        });
        Box::pin(async move { load.await.unwrap_or_default() })
    }

    fn save_value(
        &self,
        filename: &'static str,
        value: impl AsRef<str> + Send + 'static,
    ) -> LocalPreferenceFuture<bool> {
        let save =
            self.run(move |directory| write_value(&directory.join(filename), value.as_ref()));
        Box::pin(async move { save.await.is_ok() })
    }
}

impl AppearancePreferenceStore for WorkspacePreferencesStore {
    fn load(&self) -> AppearanceStorageFuture<AppearancePreference> {
        self.run(load_preference)
    }

    fn save(&self, preference: AppearancePreference) -> AppearanceStorageFuture<()> {
        self.run(move |directory| save_preference(directory, preference))
    }
}

impl LocalPreferenceStore<NavigationPreferences> for WorkspacePreferencesStore {
    fn load_local(&self) -> LocalPreferenceFuture<NavigationPreferences> {
        self.load_value(NAVIGATION_FILE, NavigationPreferences::from_storage)
    }

    fn save_local(&self, preferences: NavigationPreferences) -> LocalPreferenceFuture<bool> {
        self.save_value(NAVIGATION_FILE, preferences.storage_value())
    }
}

impl LocalPreferenceStore<TypingIndicatorVisibility> for WorkspacePreferencesStore {
    fn load_local(&self) -> LocalPreferenceFuture<TypingIndicatorVisibility> {
        self.load_value(
            TYPING_INDICATOR_FILE,
            TypingIndicatorVisibility::from_storage,
        )
    }

    fn save_local(&self, preference: TypingIndicatorVisibility) -> LocalPreferenceFuture<bool> {
        self.save_value(TYPING_INDICATOR_FILE, preference.storage_value())
    }
}

impl LocalPreferenceStore<HomeUnreadDot> for WorkspacePreferencesStore {
    fn load_local(&self) -> LocalPreferenceFuture<HomeUnreadDot> {
        self.load_value(HOME_UNREAD_DOT_FILE, HomeUnreadDot::from_storage)
    }

    fn save_local(&self, preference: HomeUnreadDot) -> LocalPreferenceFuture<bool> {
        self.save_value(HOME_UNREAD_DOT_FILE, preference.storage_value())
    }
}

const HOME_UNREAD_DOT_FILE: &str = "home-unread-dot";

const TYPING_INDICATOR_FILE: &str = "typing-indicator";

const NAVIGATION_FILE: &str = "navigation";

const FILE_NAME: &str = "appearance";

fn load_preference(directory: &Path) -> std::io::Result<AppearancePreference> {
    let value = read_value(&directory.join(FILE_NAME))?;
    Ok(AppearancePreference::from_storage(value.as_deref()))
}

fn save_preference(directory: &Path, preference: AppearancePreference) -> std::io::Result<()> {
    write_value(&directory.join(FILE_NAME), preference.storage_value())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn restores_all_choices_and_uses_system_for_missing_or_unknown_records() {
        let temp = tempfile::tempdir().unwrap();
        let directory = temp.path().join("new-config");
        assert_eq!(
            load_preference(&directory).unwrap(),
            AppearancePreference::System
        );
        for preference in AppearancePreference::OPTIONS {
            save_preference(&directory, preference).unwrap();
            assert_eq!(load_preference(&directory).unwrap(), preference);
        }
        fs::write(directory.join(FILE_NAME), "unknown").unwrap();
        assert_eq!(
            load_preference(&directory).unwrap(),
            AppearancePreference::System
        );
    }

    #[test]
    fn surfaces_filesystem_errors() {
        let temp = tempfile::tempdir().unwrap();
        let directory = temp.path().join("occupied");
        fs::write(&directory, []).unwrap();
        assert!(save_preference(&directory, AppearancePreference::Dark).is_err());
        assert!(load_preference(&directory).is_err());
    }
}

const CALL_DEVICES_FILE: &str = "call-devices";

impl LocalPreferenceStore<CallDevicePreferences> for WorkspacePreferencesStore {
    fn load_local(&self) -> LocalPreferenceFuture<CallDevicePreferences> {
        self.load_value(CALL_DEVICES_FILE, CallDevicePreferences::from_storage)
    }

    fn save_local(&self, preferences: CallDevicePreferences) -> LocalPreferenceFuture<bool> {
        self.save_value(CALL_DEVICES_FILE, preferences.storage_value())
    }
}
