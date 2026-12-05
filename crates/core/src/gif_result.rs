use url::Url;

#[derive(Clone)]
pub struct GifResult {
    pub title: String,
    pub credit: Option<String>,
    pub preview: Option<Url>,
    pub original: Option<Url>,
}
