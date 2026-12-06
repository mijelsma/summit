use std::{future::Future, pin::Pin};

pub type LocalPreferenceFuture<T> = Pin<Box<dyn Future<Output = T>>>;

/// Device-local workspace preferences shared across accounts.
pub trait LocalPreferenceStore<T> {
    fn load_local(&self) -> LocalPreferenceFuture<T>;
    fn save_local(&self, preference: T) -> LocalPreferenceFuture<bool>;
}
