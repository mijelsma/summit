#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GifPreferences {
    pub enabled: bool,
    pub has_key: bool,
}

impl GifPreferences {
    pub fn available(self) -> bool {
        self.enabled && self.has_key
    }
}
