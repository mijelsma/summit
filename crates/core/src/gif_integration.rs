use std::{future::Future, pin::Pin};

use crate::{GifError, GifPage, GifPreferenceChange, GifPreferences, GifResult};

/// The UI only receives the presence of a credential. It never reads its value back.
pub trait GifIntegration {
    fn preferences(&self) -> GifFuture<GifPreferences>;
    fn update(&self, change: GifPreferenceChange) -> GifFuture<GifPreferences>;
    fn search(&self, query: String, offset: u32) -> GifFuture<GifPage>;
    fn preview(&self, result: GifResult) -> GifFuture<Vec<u8>>;
    fn download(&self, result: GifResult) -> GifFuture<Vec<u8>>;
}

pub type GifFuture<T> = Pin<Box<dyn Future<Output = Result<T, GifError>>>>;
