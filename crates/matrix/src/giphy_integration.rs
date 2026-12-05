mod http;
mod preferences;

use std::rc::Rc;

use matrix_workspace_core::{
    ATTACHMENT_BUFFER_LIMIT, GifError, GifFuture, GifIntegration, GifPage, GifPreferenceChange,
    GifPreferences, GifResult,
};
use serde::Deserialize;
use tokio::sync::Mutex;
use url::Url;

use self::http::Http;

const SEARCH_URL: &str = "https://api.giphy.com/v1/gifs/search";
const PAGE_SIZE: u32 = 8;
const SEARCH_RESPONSE_LIMIT: usize = 1024 * 1024;
const PREVIEW_LIMIT: usize = 512 * 1024;

#[derive(Clone)]
pub struct GiphyIntegration {
    http: Http,
    preferences: Rc<Mutex<()>>,
}

impl Default for GiphyIntegration {
    fn default() -> Self {
        Self {
            http: Http::new(),
            preferences: Rc::new(Mutex::new(())),
        }
    }
}

impl GifIntegration for GiphyIntegration {
    fn preferences(&self) -> GifFuture<GifPreferences> {
        let service = self.clone();
        Box::pin(async move { Ok(service.load(None).await?.status()) })
    }

    fn update(&self, change: GifPreferenceChange) -> GifFuture<GifPreferences> {
        let service = self.clone();
        Box::pin(async move { Ok(service.load(Some(change)).await?.status()) })
    }

    fn search(&self, query: String, offset: u32) -> GifFuture<GifPage> {
        let service = self.clone();
        Box::pin(async move {
            let key = service.load(None).await?.into_key()?;
            let url = search_request(key.as_str(), &query, offset)?;
            drop(key);
            let bytes = service.http.get(url, SEARCH_RESPONSE_LIMIT, false).await?;
            decode_results(&bytes)
        })
    }

    fn preview(&self, result: GifResult) -> GifFuture<Vec<u8>> {
        self.media(result.preview, PREVIEW_LIMIT)
    }

    fn download(&self, result: GifResult) -> GifFuture<Vec<u8>> {
        self.media(result.original, ATTACHMENT_BUFFER_LIMIT)
    }
}

impl GiphyIntegration {
    async fn load(
        &self,
        change: Option<GifPreferenceChange>,
    ) -> Result<preferences::StoredPreferences, GifError> {
        let _guard = self.preferences.lock().await;
        preferences::load(change).await
    }

    fn media(&self, url: Option<Url>, limit: usize) -> GifFuture<Vec<u8>> {
        let service = self.clone();
        Box::pin(async move {
            service.load(None).await?.into_key()?;
            let url = url.filter(is_provider_url).ok_or(GifError::InvalidGif)?;
            let bytes = service.http.get(url, limit, true).await?;
            if !matches!(bytes.get(..6), Some(b"GIF87a" | b"GIF89a")) {
                return Err(GifError::InvalidGif);
            }
            Ok(bytes)
        })
    }
}

fn search_request(key: &str, query: &str, offset: u32) -> Result<Url, GifError> {
    if query.trim().is_empty() || query.chars().count() > 50 || offset > 4999 {
        return Err(GifError::InvalidQuery);
    }
    let mut url = Url::parse(SEARCH_URL).map_err(|_| GifError::Connection)?;
    url.query_pairs_mut()
        .append_pair("api_key", key)
        .append_pair("q", query)
        .append_pair("rating", "g")
        .append_pair("limit", &PAGE_SIZE.to_string())
        .append_pair("offset", &offset.to_string());
    Ok(url)
}

fn is_https(url: &Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.host_str().is_some()
}

fn is_provider_url(url: &Url) -> bool {
    is_https(url)
        && url
            .host_str()
            .is_some_and(|host| host == "giphy.com" || host.ends_with(".giphy.com"))
}

#[derive(Deserialize)]
struct SearchResponse {
    data: Vec<SearchResult>,
    pagination: Pagination,
}

#[derive(Deserialize)]
struct Pagination {
    count: u32,
    offset: u32,
    total_count: u32,
}

#[derive(Deserialize)]
struct SearchResult {
    title: Option<String>,
    url: Option<String>,
    source: Option<String>,
    username: Option<String>,
    user: Option<Creator>,
    images: Renditions,
}

#[derive(Deserialize)]
struct Creator {
    display_name: Option<String>,
}

#[derive(Deserialize)]
struct Renditions {
    fixed_height_small: Option<Rendition>,
    fixed_width_small: Option<Rendition>,
    downsized: Option<Rendition>,
    original: Option<Rendition>,
}

#[derive(Deserialize)]
struct Rendition {
    url: Option<String>,
}

impl Rendition {
    fn media_url(self) -> Option<Url> {
        Url::parse(self.url.as_deref()?)
            .ok()
            .filter(is_provider_url)
    }
}

fn bounded_text(text: Option<String>) -> Option<String> {
    let text = text?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.chars().take(200).collect())
}

fn decode_results(bytes: &[u8]) -> Result<GifPage, GifError> {
    let response: SearchResponse =
        serde_json::from_slice(bytes).map_err(|_| GifError::Connection)?;
    let pagination = response.pagination;
    let next = pagination.offset.saturating_add(pagination.count);
    let next_offset =
        (pagination.count > 0 && next < pagination.total_count && next <= 4999).then_some(next);
    let results = response
        .data
        .into_iter()
        .take(PAGE_SIZE as usize)
        .map(|result| {
            let Renditions {
                fixed_height_small,
                fixed_width_small,
                downsized,
                original,
            } = result.images;
            GifResult {
                title: bounded_text(result.title).unwrap_or_else(|| "GIF".into()),
                credit: bounded_text(result.user.and_then(|creator| creator.display_name))
                    .or_else(|| bounded_text(result.username)),
                source: [result.source, result.url]
                    .into_iter()
                    .flatten()
                    .find_map(|value| Url::parse(&value).ok().filter(is_https)),
                preview: fixed_height_small
                    .and_then(Rendition::media_url)
                    .or_else(|| fixed_width_small.and_then(Rendition::media_url)),
                original: downsized
                    .and_then(Rendition::media_url)
                    .or_else(|| original.and_then(Rendition::media_url)),
            }
        })
        .collect();
    Ok(GifPage {
        results,
        next_offset,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_encodes_the_explicit_query_and_only_provider_parameters() {
        let request = search_request("fixture-key", "cats & dogs", 8).unwrap();
        assert_eq!(request.host_str(), Some("api.giphy.com"));
        let pairs = request.query_pairs().collect::<Vec<_>>();
        assert_eq!(
            pairs
                .iter()
                .map(|(key, _)| key.as_ref())
                .collect::<Vec<_>>(),
            ["api_key", "q", "rating", "limit", "offset"]
        );
        assert_eq!(pairs[1].1, "cats & dogs");
        assert!(matches!(
            search_request("fixture-key", &"x".repeat(51), 0),
            Err(GifError::InvalidQuery)
        ));
    }

    #[test]
    fn decodes_attribution_and_keeps_provider_urls_in_order() {
        let page = decode_results(br#"{
            "pagination":{"count":2,"offset":8,"total_count":11},
            "data":[
                {"title":"First","source":"https://example.org/creator","username":"fallback",
                 "user":{"display_name":"Artist"},"images":{
                    "fixed_height_small":{"url":"https://media1.giphy.com/first/100.gif?context=preview"},
                    "downsized":{"url":"https://i.giphy.com/first.gif?context=send"}}},
                {"title":"Second","images":{"original":{"url":"https://giphy.com.example.org/item.gif"}}}
            ]}"#).unwrap();
        assert_eq!(page.next_offset, Some(10));
        assert_eq!(page.results[0].credit.as_deref(), Some("Artist"));
        assert_eq!(
            page.results[0].source.as_ref().unwrap().host_str(),
            Some("example.org")
        );
        assert_eq!(
            page.results[0].original.as_ref().unwrap().query(),
            Some("context=send")
        );
        assert_eq!(page.results[1].title, "Second");
        assert!(page.results[1].original.is_none());
    }
}
