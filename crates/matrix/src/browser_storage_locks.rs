use std::{cell::RefCell, rc::Rc};

use js_sys::{Function, Object, Promise, Reflect};
use wasm_bindgen::{JsCast as _, JsValue, prelude::wasm_bindgen};
use wasm_bindgen_futures::JsFuture;
use web_sys::AbortController;

#[wasm_bindgen]
extern "C" {
    // The browser API is available independently of web-sys's unstable bindings.
    #[wasm_bindgen(typescript_type = "LockManager")]
    pub type BrowserStorageLocks;

    #[wasm_bindgen(method, catch, js_name = request)]
    fn request(
        this: &BrowserStorageLocks,
        key: &str,
        options: &Object,
        callback: &Function,
    ) -> Result<Promise, JsValue>;
}

impl BrowserStorageLocks {
    pub fn available() -> Option<Self> {
        let navigator = Reflect::get(web_sys::window()?.as_ref(), &"navigator".into()).ok()?;
        let locks = Reflect::get(&navigator, &"locks".into()).ok()?;
        locks.is_object().then(|| locks.unchecked_into())
    }

    /// Serialize a synchronous storage change with other tabs of this origin.
    pub async fn write<T: 'static>(
        &self,
        key: &str,
        operation: impl FnOnce() -> T + 'static,
    ) -> Option<T> {
        let output = Rc::new(RefCell::new(None));
        let callback_output = output.clone();
        let callback = wasm_bindgen::closure::Closure::once(move |_: JsValue| {
            callback_output.replace(Some(operation()));
        });
        // Abort a queued request before its callback is dropped on account changes.
        let cancellation = CancelLockRequest(AbortController::new().ok()?);
        let options = Object::new();
        Reflect::set(&options, &"signal".into(), cancellation.0.signal().as_ref()).ok()?;
        let result = self
            .request(key, &options, callback.as_ref().unchecked_ref())
            .ok()?;
        JsFuture::from(result).await.ok()?;
        output.take()
    }
}

struct CancelLockRequest(AbortController);

impl Drop for CancelLockRequest {
    fn drop(&mut self) {
        self.0.abort();
    }
}
