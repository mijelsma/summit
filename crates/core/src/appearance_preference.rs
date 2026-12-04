#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AppearancePreference {
    #[default]
    System,
    Light,
    Dark,
}

impl AppearancePreference {
    pub const OPTIONS: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    pub fn storage_value(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn from_storage(value: &str) -> Self {
        Self::OPTIONS
            .into_iter()
            .find(|option| option.storage_value() == value)
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::AppearancePreference;

    #[test]
    fn preserves_every_stored_option_and_falls_back_to_system_for_unknown_values() {
        for preference in AppearancePreference::OPTIONS {
            assert_eq!(
                AppearancePreference::from_storage(preference.storage_value()),
                preference
            );
        }
        assert_eq!(
            AppearancePreference::from_storage("unknown"),
            AppearancePreference::System
        );
    }
}
