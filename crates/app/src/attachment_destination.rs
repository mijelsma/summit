use std::{future::Future, pin::Pin};

use gpui_kit::App;

#[cfg(target_family = "wasm")]
mod browser;
#[cfg(not(target_family = "wasm"))]
mod native;
#[cfg(target_family = "wasm")]
pub(crate) use browser::AttachmentDestination;
#[cfg(not(target_family = "wasm"))]
pub(crate) use native::AttachmentDestination;

#[derive(Clone, Copy)]
pub(crate) struct SaveAttachmentFailed;

pub(crate) type ChooseAttachmentDestination =
    Pin<Box<dyn Future<Output = Result<Option<AttachmentDestination>, SaveAttachmentFailed>>>>;

pub(crate) fn choose_attachment_destination(name: &str, cx: &App) -> ChooseAttachmentDestination {
    let name = name.replace(['/', '\\', ':', '<', '>', '"', '|', '?', '*'], "_");
    let name = name.trim_end_matches([' ', '.']);
    let name = if name.is_empty() { "Attachment" } else { name };
    AttachmentDestination::choose(name, cx)
}
