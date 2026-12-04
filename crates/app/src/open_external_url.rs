use gpui_kit::App;

#[cfg(not(target_family = "wasm"))]
pub(crate) fn open_external_url(url: &str, cx: &mut App) {
    cx.open_url(url);
}

#[cfg(target_family = "wasm")]
pub(crate) fn open_external_url(url: &str, _: &mut App) {
    if let Some(window) = web_sys::window() {
        let _ = window.open_with_url_and_target_and_features(url, "_blank", "noopener,noreferrer");
    }
}
