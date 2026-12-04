use crate::display_label::{bounded_label, is_visible_label_character};

const DEVICE_NAME_LIMIT: usize = 80;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeviceName(String);

impl DeviceName {
    pub fn parse(value: &str) -> Option<Self> {
        let trimmed = value.trim();
        if trimmed.is_empty()
            || trimmed.chars().count() > DEVICE_NAME_LIMIT
            || !value.chars().all(is_visible_label_character)
        {
            return None;
        }
        Some(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn from_server(value: &str) -> Option<Self> {
        bounded_label(value, DEVICE_NAME_LIMIT).map(Self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_a_visible_bounded_device_name() {
        assert_eq!(
            DeviceName::parse("  Zoë’s Mac  ").unwrap().as_str(),
            "Zoë’s Mac"
        );
        for invalid in ["", "  ", "Device\n", "Device\u{202e}"] {
            assert!(DeviceName::parse(invalid).is_none());
        }
        assert!(DeviceName::parse(&"é".repeat(80)).is_some());
        assert!(DeviceName::parse(&"é".repeat(81)).is_none());
    }
}
