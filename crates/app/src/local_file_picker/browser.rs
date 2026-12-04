use std::{cell::RefCell, rc::Rc};

use futures_channel::oneshot;
use js_sys::Uint8Array;
use wasm_bindgen::{JsCast, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Event, HtmlInputElement};

use super::{PickerError, SelectedLocalFile};

pub(super) struct FileInput {
    input: HtmlInputElement,
    changed: Closure<dyn FnMut(Event)>,
    cancelled: Closure<dyn FnMut(Event)>,
    file: oneshot::Receiver<Option<web_sys::File>>,
}

impl FileInput {
    pub(super) fn open() -> Result<Self, PickerError> {
        let document = web_sys::window()
            .and_then(|window| window.document())
            .ok_or(PickerError::Unreadable)?;
        let input = document
            .create_element("input")
            .ok()
            .and_then(|input| input.dyn_into::<HtmlInputElement>().ok())
            .ok_or(PickerError::Unreadable)?;
        input.set_type("file");
        input.set_hidden(true);
        let (sender, file) = oneshot::channel();
        let sender = Rc::new(RefCell::new(Some(sender)));
        let changed = {
            let sender = sender.clone();
            let input = input.clone();
            Closure::new(move |_: Event| {
                if let Some(sender) = sender.borrow_mut().take() {
                    let _ = sender.send(input.files().and_then(|files| files.get(0)));
                }
            })
        };
        let cancelled = Closure::new(move |_: Event| {
            if let Some(sender) = sender.borrow_mut().take() {
                let _ = sender.send(None);
            }
        });
        let dialog = Self {
            input,
            changed,
            cancelled,
            file,
        };
        dialog
            .input
            .add_event_listener_with_callback("change", dialog.changed.as_ref().unchecked_ref())
            .map_err(|_| PickerError::Unreadable)?;
        dialog
            .input
            .add_event_listener_with_callback("cancel", dialog.cancelled.as_ref().unchecked_ref())
            .map_err(|_| PickerError::Unreadable)?;
        document
            .body()
            .ok_or(PickerError::Unreadable)?
            .append_child(&dialog.input)
            .map_err(|_| PickerError::Unreadable)?;
        dialog.input.click();
        Ok(dialog)
    }

    pub(super) async fn read(
        mut self,
        limit: usize,
    ) -> Result<Option<SelectedLocalFile>, PickerError> {
        let Some(file) = (&mut self.file)
            .await
            .map_err(|_| PickerError::Unreadable)?
        else {
            return Ok(None);
        };
        drop(self);
        if file.size() > limit as f64 {
            return Err(PickerError::TooLarge);
        }
        let bytes = JsFuture::from(file.array_buffer())
            .await
            .map_err(|_| PickerError::Unreadable)?;
        Ok(Some(SelectedLocalFile {
            name: file.name(),
            bytes: Uint8Array::new(&bytes).to_vec(),
        }))
    }
}

impl Drop for FileInput {
    fn drop(&mut self) {
        let _ = self
            .input
            .remove_event_listener_with_callback("change", self.changed.as_ref().unchecked_ref());
        let _ = self
            .input
            .remove_event_listener_with_callback("cancel", self.cancelled.as_ref().unchecked_ref());
        self.input.remove();
    }
}
