#[cfg(target_family = "wasm")]
mod browser;

use std::{future::Future, pin::Pin};

use gpui_kit::App;

#[derive(Clone, Copy)]
pub(crate) enum PickerError {
    Unreadable,
    TooLarge,
}

pub(crate) struct SelectedLocalFile {
    pub(crate) name: String,
    pub(crate) bytes: Vec<u8>,
}

type LocalFileSelection =
    Pin<Box<dyn Future<Output = Result<Option<SelectedLocalFile>, PickerError>>>>;

#[cfg(target_family = "wasm")]
pub(crate) fn pick_local_file(_title: &'static str, limit: usize, _cx: &App) -> LocalFileSelection {
    // The browser must open the selector within the original click or key event.
    let dialog = browser::FileInput::open();
    Box::pin(async move { dialog?.read(limit).await })
}

#[cfg(not(target_family = "wasm"))]
pub(crate) fn pick_local_file(title: &'static str, limit: usize, cx: &App) -> LocalFileSelection {
    use std::{fs, io::Read};

    use gpui_kit::PathPromptOptions;

    let prompt = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some(title.into()),
    });
    let background = cx.background_executor().clone();
    Box::pin(async move {
        let paths = prompt
            .await
            .map_err(|_| PickerError::Unreadable)?
            .map_err(|_| PickerError::Unreadable)?;
        let Some(path) = paths.and_then(|paths| paths.into_iter().next()) else {
            return Ok(None);
        };
        background
            .spawn(async move {
                let name = path
                    .file_name()
                    .ok_or(PickerError::Unreadable)?
                    .to_string_lossy()
                    .into_owned();
                let metadata = fs::metadata(&path).map_err(|_| PickerError::Unreadable)?;
                if !metadata.is_file() {
                    return Err(PickerError::Unreadable);
                }
                if metadata.len() > limit as u64 {
                    return Err(PickerError::TooLarge);
                }
                let file = fs::File::open(&path).map_err(|_| PickerError::Unreadable)?;
                let mut bytes = Vec::new();
                file.take(limit as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|_| PickerError::Unreadable)?;
                if bytes.len() > limit {
                    return Err(PickerError::TooLarge);
                }
                Ok(Some(SelectedLocalFile { name, bytes }))
            })
            .await
    })
}
