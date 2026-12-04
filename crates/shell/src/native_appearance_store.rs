use crate::native_preference_file::{preferences_directory, read_value, write_value};
use gpui_kit::{App, BackgroundExecutor};
use matrix_workspace_core::{
    AppearancePreference, AppearancePreferenceStore, AppearanceStorageFuture,
    AppearanceStorageUnavailable,
};
use std::path::{Path, PathBuf};

pub(crate) struct AppearanceStore {
    config_directory: Option<PathBuf>,
    executor: BackgroundExecutor,
}

impl AppearanceStore {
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
}

impl AppearancePreferenceStore for AppearanceStore {
    fn load(&self) -> AppearanceStorageFuture<AppearancePreference> {
        self.run(load_preference)
    }

    fn save(&self, preference: AppearancePreference) -> AppearanceStorageFuture<()> {
        self.run(move |directory| save_preference(directory, preference))
    }
}

const FILE_NAME: &str = "appearance";

fn load_preference(directory: &Path) -> std::io::Result<AppearancePreference> {
    let value = read_value(&directory.join(FILE_NAME))?;
    Ok(value.as_deref().map_or(
        AppearancePreference::System,
        AppearancePreference::from_storage,
    ))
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
