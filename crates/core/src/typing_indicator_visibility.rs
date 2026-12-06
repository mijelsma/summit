#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TypingIndicatorVisibility {
    #[default]
    Show,
    Hide,
}

impl TypingIndicatorVisibility {
    pub fn from_storage(value: Option<&str>) -> Self {
        match value {
            Some("hide") => Self::Hide,
            _ => Self::Show,
        }
    }

    pub fn storage_value(self) -> &'static str {
        match self {
            Self::Show => "show",
            Self::Hide => "hide",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_hide_and_defaults_to_show_for_missing_or_unknown_values() {
        for preference in [
            TypingIndicatorVisibility::Show,
            TypingIndicatorVisibility::Hide,
        ] {
            assert_eq!(
                TypingIndicatorVisibility::from_storage(Some(preference.storage_value())),
                preference
            );
        }
        assert_eq!(
            TypingIndicatorVisibility::from_storage(None),
            TypingIndicatorVisibility::Show
        );
        assert_eq!(
            TypingIndicatorVisibility::from_storage(Some("unknown")),
            TypingIndicatorVisibility::Show
        );
    }
}
