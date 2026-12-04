use gpui_kit::{App, Entity};
use js_sys::Reflect;
use matrix_workspace_client::WorkspaceScreen;
use wasm_bindgen::{JsCast as _, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortSignal, Request, RequestCache, RequestCredentials, RequestInit, RequestMode,
    RequestRedirect, Response, Window,
};

pub(super) fn connect(screen: &Entity<WorkspaceScreen>, cx: &mut App) {
    let (Some(commit), Some(base), Some(window)) = (
        option_env!("SUMMIT_WEB_COMMIT"),
        option_env!("SUMMIT_WEB_BASE_PATH"),
        web_sys::window(),
    ) else {
        return;
    };
    let location = window.location();
    screen.update(cx, |screen, cx| {
        screen.watch_for_update(
            move || {
                let window = window.clone();
                async move { check(&window, base, commit).await }
            },
            move || location.reload().is_ok(),
            cx,
        );
    });
}

async fn check(window: &Window, base: &str, running_commit: &str) -> Option<bool> {
    let options = RequestInit::new();
    options.set_mode(RequestMode::SameOrigin);
    options.set_credentials(RequestCredentials::Omit);
    options.set_redirect(RequestRedirect::Error);
    options.set_cache(RequestCache::NoStore);
    let deadline = AbortSignal::timeout_with_u32(5_000);
    options.set_signal(Some(&deadline));
    let request =
        Request::new_with_str_and_init(&format!("{base}candidate.json"), &options).ok()?;
    let response: Response = JsFuture::from(window.fetch_with_request(&request))
        .await
        .ok()?
        .dyn_into()
        .ok()?;
    if !response.ok() {
        return None;
    }
    let deployment = JsFuture::from(response.json().ok()?).await.ok()?;
    let field = |key| {
        Reflect::get(&deployment, &JsValue::from_str(key))
            .ok()?
            .as_string()
    };
    let deployed_commit = field("commit")?;
    if field("target")?.as_str() != "wasm32-unknown-unknown"
        || field("base_path")?.as_str() != base
        || !matches!(deployed_commit.len(), 40 | 64)
        || !deployed_commit.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return None;
    }
    Some(deployed_commit != running_commit)
}
