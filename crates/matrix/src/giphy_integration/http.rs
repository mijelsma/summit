use matrix_workspace_core::GifError;
use std::time::Duration;
use url::Url;

const TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone)]
pub(super) struct Http {
    #[cfg(not(target_family = "wasm"))]
    client: Option<reqwest::Client>,
}

impl Http {
    pub(super) fn new() -> Self {
        Self {
            #[cfg(not(target_family = "wasm"))]
            client: reqwest::Client::builder()
                .https_only(true)
                .redirect(reqwest::redirect::Policy::none())
                .referer(false)
                .no_proxy()
                .timeout(TIMEOUT)
                .build()
                .ok(),
        }
    }

    pub(super) async fn get(&self, url: Url, limit: usize, gif: bool) -> Result<Vec<u8>, GifError> {
        #[cfg(not(target_family = "wasm"))]
        {
            use futures_util::{StreamExt as _, pin_mut};
            use reqwest::header::CONTENT_TYPE;

            let client = self.client.as_ref().ok_or(GifError::Connection)?;
            let response = client
                .get(url)
                .send()
                .await
                .map_err(|_| GifError::Connection)?;
            validate_response(
                response.status().as_u16(),
                response
                    .headers()
                    .get(CONTENT_TYPE)
                    .and_then(|value| value.to_str().ok()),
                response.content_length(),
                limit,
                gif,
            )?;
            let stream = response.bytes_stream();
            pin_mut!(stream);
            let mut bytes = Vec::new();
            while let Some(chunk) = stream.next().await {
                let chunk = chunk.map_err(|_| GifError::Connection)?;
                check_size(bytes.len().saturating_add(chunk.len()), limit)?;
                bytes.extend_from_slice(&chunk);
            }
            Ok(bytes)
        }

        #[cfg(target_family = "wasm")]
        {
            browser_get(url, limit, gif).await
        }
    }
}

fn validate_response(
    status: u16,
    content_type: Option<&str>,
    content_length: Option<u64>,
    limit: usize,
    gif: bool,
) -> Result<(), GifError> {
    match status {
        200 => {}
        401 | 403 if !gif => return Err(GifError::InvalidKey),
        429 => return Err(GifError::RateLimited),
        _ => return Err(GifError::Connection),
    }
    if content_length.is_some_and(|length| length > limit as u64) {
        return Err(GifError::TooLarge);
    }
    if gif
        && !content_type
            .and_then(|value| value.split(';').next())
            .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("image/gif"))
    {
        return Err(GifError::InvalidGif);
    }
    Ok(())
}

fn check_size(size: usize, limit: usize) -> Result<(), GifError> {
    if size > limit {
        return Err(GifError::TooLarge);
    }
    Ok(())
}

#[cfg(target_family = "wasm")]
async fn browser_get(url: Url, limit: usize, gif: bool) -> Result<Vec<u8>, GifError> {
    use js_sys::{Reflect, Uint8Array};
    use wasm_bindgen::JsCast as _;
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{
        AbortController, ReadableStreamDefaultReader, ReferrerPolicy, Request, RequestCache,
        RequestCredentials, RequestInit, RequestRedirect, Response,
    };

    struct AbortOnDrop(AbortController);
    impl Drop for AbortOnDrop {
        fn drop(&mut self) {
            self.0.abort();
        }
    }

    let controller = AbortOnDrop(AbortController::new().map_err(|_| GifError::Connection)?);
    let cancel = controller.0.clone();
    let _timeout =
        gloo_timers::callback::Timeout::new(TIMEOUT.as_millis() as u32, move || cancel.abort());
    let options = RequestInit::new();
    options.set_credentials(RequestCredentials::Omit);
    options.set_redirect(RequestRedirect::Error);
    options.set_referrer_policy(ReferrerPolicy::NoReferrer);
    options.set_cache(RequestCache::NoStore);
    options.set_signal(Some(&controller.0.signal()));
    let request =
        Request::new_with_str_and_init(url.as_str(), &options).map_err(|_| GifError::Connection)?;
    let window = web_sys::window().ok_or(GifError::Connection)?;
    let response: Response = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|_| GifError::Connection)?
        .dyn_into()
        .map_err(|_| GifError::Connection)?;
    let headers = response.headers();
    let content_type = headers.get("Content-Type").ok().flatten();
    let content_length = headers
        .get("Content-Length")
        .ok()
        .flatten()
        .and_then(|size| size.parse().ok());
    validate_response(
        response.status(),
        content_type.as_deref(),
        content_length,
        limit,
        gif,
    )?;

    let reader: ReadableStreamDefaultReader = response
        .body()
        .ok_or(GifError::Connection)?
        .get_reader()
        .dyn_into()
        .map_err(|_| GifError::Connection)?;
    let mut bytes = Vec::new();
    loop {
        let chunk = JsFuture::from(reader.read())
            .await
            .map_err(|_| GifError::Connection)?;
        let done = Reflect::get(&chunk, &"done".into()).map_err(|_| GifError::Connection)?;
        if done.as_bool() == Some(true) {
            return Ok(bytes);
        }
        let value = Reflect::get(&chunk, &"value".into()).map_err(|_| GifError::Connection)?;
        let view = Uint8Array::new(&value);
        let start = bytes.len();
        let size = start.saturating_add(view.length() as usize);
        check_size(size, limit)?;
        bytes.resize(size, 0);
        view.copy_to(&mut bytes[start..]);
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{method, path},
    };

    #[tokio::test]
    async fn maps_provider_errors_without_following_redirects_or_forwarding_headers() {
        let server = MockServer::start().await;
        for (resource, status, expected) in [
            ("/invalid", 403, GifError::InvalidKey),
            ("/limited", 429, GifError::RateLimited),
            ("/network", 500, GifError::Connection),
            ("/redirect", 302, GifError::Connection),
        ] {
            Mock::given(method("GET"))
                .and(path(resource))
                .respond_with(
                    ResponseTemplate::new(status).insert_header("location", "/unexpected"),
                )
                .expect(1)
                .mount(&server)
                .await;
            let http = Http {
                client: Some(
                    reqwest::Client::builder()
                        .redirect(reqwest::redirect::Policy::none())
                        .build()
                        .unwrap(),
                ),
            };
            assert_eq!(
                http.get(
                    Url::parse(&format!("{}{resource}", server.uri())).unwrap(),
                    60,
                    false
                )
                .await
                .unwrap_err(),
                expected
            );
        }
        Mock::given(path("/unexpected"))
            .respond_with(ResponseTemplate::new(500))
            .expect(0)
            .mount(&server)
            .await;
        let requests = server.received_requests().await.unwrap();
        assert_eq!(requests.len(), 4);
        assert!(
            requests
                .iter()
                .all(|request| !request.headers.contains_key("authorization"))
        );
        server.verify().await;
    }

    #[test]
    fn checks_media_type_and_size_independently_of_headers() {
        assert_eq!(
            validate_response(200, Some("image/webp"), Some(1), 10, true),
            Err(GifError::InvalidGif)
        );
        assert_eq!(
            validate_response(200, Some("image/gif"), Some(11), 10, true),
            Err(GifError::TooLarge)
        );
        assert_eq!(
            validate_response(200, Some("image/gif"), None, 10, true),
            Ok(())
        );
        assert_eq!(check_size(11, 10), Err(GifError::TooLarge));
    }
}
