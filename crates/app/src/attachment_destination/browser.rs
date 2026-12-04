use gpui_kit::App;
use js_sys::{Array, Uint8Array};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{Blob, HtmlAnchorElement, Url};

use super::{ChooseAttachmentDestination, SaveAttachmentFailed};

pub(crate) struct AttachmentDestination {
    name: String,
}

impl AttachmentDestination {
    pub(super) fn choose(name: &str, _cx: &App) -> ChooseAttachmentDestination {
        let name = name.to_owned();
        Box::pin(async move { Ok(Some(Self { name })) })
    }

    pub(crate) async fn save(self, data: Vec<u8>) -> Result<(), SaveAttachmentFailed> {
        let window = web_sys::window().ok_or(SaveAttachmentFailed)?;
        let document = window.document().ok_or(SaveAttachmentFailed)?;
        let body = document.body().ok_or(SaveAttachmentFailed)?;
        let anchor = document
            .create_element("a")
            .ok()
            .and_then(|element| element.dyn_into::<HtmlAnchorElement>().ok())
            .ok_or(SaveAttachmentFailed)?;
        let bytes = Uint8Array::from(data.as_slice());
        let parts = Array::of1(bytes.as_ref());
        let blob = Blob::new_with_u8_array_sequence(&parts).map_err(|_| SaveAttachmentFailed)?;
        let url = Url::create_object_url_with_blob(&blob).map_err(|_| SaveAttachmentFailed)?;
        anchor.set_href(&url);
        anchor.set_download(&self.name);
        anchor.set_hidden(true);
        let appended = body.append_child(&anchor);
        if appended.is_ok() {
            anchor.click();
            anchor.remove();
        }
        // Keep the object URL valid until the browser has started its save.
        let delayed_url = url.clone();
        let revoke = Closure::once_into_js(move || {
            let _ = Url::revoke_object_url(&delayed_url);
        });
        if window
            .set_timeout_with_callback_and_timeout_and_arguments_0(revoke.unchecked_ref(), 1000)
            .is_err()
        {
            let _ = Url::revoke_object_url(&url);
        }
        appended.map(|_| ()).map_err(|_| SaveAttachmentFailed)
    }
}
