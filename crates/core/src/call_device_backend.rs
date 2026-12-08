use std::{future::Future, pin::Pin};

use crate::CallDeviceKind;

pub type CallDeviceFuture<T> = Pin<Box<dyn Future<Output = Result<T, CallDeviceError>>>>;

pub trait CallDeviceBackend {
    fn devices(&self) -> CallDeviceFuture<CallDeviceInventory>;

    /// Opens one local input for an explicit check. Dropping the check releases it.
    fn check(
        &self,
        input: CallDeviceKind,
        id: Option<String>,
    ) -> CallDeviceFuture<Box<dyn CallDeviceCheck>>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CallDeviceError {
    PermissionDenied,
    Missing,
    Unavailable,
}

#[derive(Debug)]
pub struct CallDevice {
    pub kind: CallDeviceKind,
    pub id: String,
    pub label: String,
}

#[derive(Debug, Default)]
pub struct CallDeviceInventory {
    pub devices: Vec<CallDevice>,
    pub can_select_speaker: bool,
    pub can_preview_camera: bool,
}

pub trait CallDeviceCheck {
    fn sample(&mut self) -> Result<Option<CallDeviceSample>, CallDeviceError>;
}

pub enum CallDeviceSample {
    Microphone(f32),
    Camera {
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
}
