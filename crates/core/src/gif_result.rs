use url::Url;

#[derive(Clone)]
pub struct GifResult {
    pub title: String,
    pub credit: Option<String>,
    pub source: Option<Url>,
    pub preview: Option<Url>,
    pub original: Option<Url>,
}
