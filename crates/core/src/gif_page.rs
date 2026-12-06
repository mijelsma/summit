use crate::GifResult;

pub struct GifPage {
    pub results: Vec<GifResult>,
    pub next_offset: Option<u32>,
}
