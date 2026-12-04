use crate::{
    ProfileError,
    display_label::{bounded_label, is_visible_label_character},
};

const PROFILE_NAME_LIMIT: usize = 255;

pub struct DisplayNameEdit(Option<String>);

impl DisplayNameEdit {
    pub fn parse(value: &str) -> Result<Self, ProfileError> {
        if !value.chars().all(is_visible_label_character) {
            return Err(ProfileError::InvalidCharacters);
        }
        let value = value.trim();
        if value.chars().count() > PROFILE_NAME_LIMIT {
            return Err(ProfileError::NameTooLong);
        }
        Ok(Self((!value.is_empty()).then(|| value.to_owned())))
    }

    pub fn value(&self) -> Option<&str> {
        self.0.as_deref()
    }

    pub fn existing_name(value: &str) -> Option<String> {
        bounded_label(value, PROFILE_NAME_LIMIT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_a_display_name_or_an_explicit_clear() {
        assert_eq!(
            DisplayNameEdit::parse("  Zoë 🌿  ").unwrap().value(),
            Some("Zoë 🌿")
        );
        assert_eq!(DisplayNameEdit::parse("  ").unwrap().value(), None);
        assert!(matches!(
            DisplayNameEdit::parse("\nAlice"),
            Err(ProfileError::InvalidCharacters)
        ));
        assert!(matches!(
            DisplayNameEdit::parse("Alice\u{202e}"),
            Err(ProfileError::InvalidCharacters)
        ));
        assert!(DisplayNameEdit::parse(&"ñ".repeat(255)).is_ok());
        assert!(matches!(
            DisplayNameEdit::parse(&"ñ".repeat(256)),
            Err(ProfileError::NameTooLong)
        ));
    }
}
