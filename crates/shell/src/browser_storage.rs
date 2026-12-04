use js_sys::{Function, Object, Promise, Reflect};
use wasm_bindgen::{JsCast as _, JsValue, prelude::wasm_bindgen};
use wasm_bindgen_futures::JsFuture;
use web_sys::AbortController;

pub(crate) fn local_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

#[wasm_bindgen]
extern "C" {
    // The browser API is available independently of web-sys's unstable bindings.
    #[wasm_bindgen(typescript_type = "LockManager")]
    pub(crate) type StorageLocks;

    #[wasm_bindgen(method, catch, js_name = request)]
    fn request(
        this: &StorageLocks,
        key: &str,
        options: &Object,
        callback: &Function,
    ) -> Result<Promise, JsValue>;
}

impl StorageLocks {
    pub(crate) fn available() -> Option<Self> {
        let navigator = Reflect::get(web_sys::window()?.as_ref(), &"navigator".into()).ok()?;
        let locks = Reflect::get(&navigator, &"locks".into()).ok()?;
        locks.is_object().then(|| locks.unchecked_into())
    }

    pub(crate) async fn write(
        &self,
        key: &str,
        operation: impl FnOnce() -> bool + 'static,
    ) -> Option<bool> {
        let callback = wasm_bindgen::closure::Closure::once(move |_: JsValue| operation());
        // Abort a queued request before its callback is dropped on account changes.
        let cancellation = CancelLockRequest(AbortController::new().ok()?);
        let options = Object::new();
        Reflect::set(&options, &"signal".into(), cancellation.0.signal().as_ref()).ok()?;
        let result = self
            .request(key, &options, callback.as_ref().unchecked_ref())
            .ok()?;
        JsFuture::from(result).await.ok()?.as_bool()
    }
}

struct CancelLockRequest(AbortController);

impl Drop for CancelLockRequest {
    fn drop(&mut self) {
        self.0.abort();
    }
}
