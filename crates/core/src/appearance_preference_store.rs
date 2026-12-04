use std::{future::Future, pin::Pin};

use crate::AppearancePreference;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AppearanceStorageUnavailable;

pub type AppearanceStorageFuture<T> =
    Pin<Box<dyn Future<Output = Result<T, AppearanceStorageUnavailable>>>>;

pub trait AppearancePreferenceStore {
    fn load(&self) -> AppearanceStorageFuture<AppearancePreference>;

    fn save(&self, preference: AppearancePreference) -> AppearanceStorageFuture<()>;
}
