use gpui_kit::{App, Global};
use wasm_bindgen::{JsCast as _, closure::Closure};
use web_sys::{MediaQueryList, MediaQueryListEvent};

struct BrowserReducedMotion {
    query: MediaQueryList,
    change: Closure<dyn FnMut(MediaQueryListEvent)>,
}

impl Global for BrowserReducedMotion {}

impl Drop for BrowserReducedMotion {
    fn drop(&mut self) {
        let _ = self
            .query
            .remove_event_listener_with_callback("change", self.change.as_ref().unchecked_ref());
    }
}

pub(crate) fn connect(cx: &mut App) {
    let Some(query) = web_sys::window()
        .and_then(|window| window.match_media("(prefers-reduced-motion: reduce)").ok())
        .flatten()
    else {
        return;
    };
    // GPUI Kit follows the system setting on desktop. Supply the browser value
    // to the same GPUI flag so open dialogs and image animations update together.
    cx.set_reduce_motion(query.matches());
    let app = cx.to_async();
    let change = Closure::new(move |event: MediaQueryListEvent| {
        app.update(|cx| cx.set_reduce_motion(event.matches()));
    });
    if query
        .add_event_listener_with_callback("change", change.as_ref().unchecked_ref())
        .is_ok()
    {
        cx.set_global(BrowserReducedMotion { query, change });
    }
}
