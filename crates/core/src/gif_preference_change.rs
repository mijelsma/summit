use zeroize::Zeroizing;

pub enum GifPreferenceChange {
    Enable(bool),
    SaveKey(Zeroizing<String>),
    RemoveKey,
}

impl GifPreferenceChange {
    pub fn save_key(value: String) -> Self {
        Self::SaveKey(Zeroizing::new(value))
    }
}
