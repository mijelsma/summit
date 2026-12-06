use std::{future::Future, pin::Pin};

use crate::NavigationPreferences;

pub type NavigationPreferenceFuture<T> = Pin<Box<dyn Future<Output = T>>>;

/// Preferences for the navigation on this installation, shared across accounts.
pub trait NavigationPreferenceStore {
    fn load_navigation(&self) -> NavigationPreferenceFuture<NavigationPreferences>;
    fn save_navigation(
        &self,
        preferences: NavigationPreferences,
    ) -> NavigationPreferenceFuture<bool>;
}
