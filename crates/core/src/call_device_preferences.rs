use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};

use crate::CallDeviceKind;

/// Device-local defaults. A missing ID follows the system default.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CallDevicePreferences {
    microphone: Option<String>,
    camera: Option<String>,
    speaker: Option<String>,
}

impl CallDevicePreferences {
    pub fn selected(&self, kind: CallDeviceKind) -> Option<&str> {
        match kind {
            CallDeviceKind::Microphone => &self.microphone,
            CallDeviceKind::Camera => &self.camera,
            CallDeviceKind::Speaker => &self.speaker,
        }
        .as_deref()
    }

    pub fn select(&mut self, kind: CallDeviceKind, id: Option<String>) {
        let selection = match kind {
            CallDeviceKind::Microphone => &mut self.microphone,
            CallDeviceKind::Camera => &mut self.camera,
            CallDeviceKind::Speaker => &mut self.speaker,
        };
        *selection = id.filter(|id| !id.is_empty());
    }

    pub fn from_storage(value: Option<&str>) -> Self {
        let fields = value.and_then(|value| value.strip_prefix("1:"));
        let Some((microphone, rest)) = fields.and_then(|fields| fields.split_once(':')) else {
            return Self::default();
        };
        let Some((camera, speaker)) = rest.split_once(':') else {
            return Self::default();
        };
        if speaker.contains(':') {
            return Self::default();
        }
        let decode = |id: &str| {
            percent_decode_str(id)
                .decode_utf8()
                .ok()
                .filter(|id| !id.is_empty())
                .map(|id| id.into_owned())
        };
        Self {
            microphone: decode(microphone),
            camera: decode(camera),
            speaker: decode(speaker),
        }
    }

    pub fn storage_value(&self) -> String {
        let encode =
            |kind| utf8_percent_encode(self.selected(kind).unwrap_or_default(), NON_ALPHANUMERIC);
        format!(
            "1:{}:{}:{}",
            encode(CallDeviceKind::Microphone),
            encode(CallDeviceKind::Camera),
            encode(CallDeviceKind::Speaker)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use CallDeviceKind::*;

    #[test]
    fn device_ids_round_trip_and_can_return_to_system_default() {
        let mut preferences = CallDevicePreferences::default();
        preferences.select(Microphone, Some("coreaudio:入力%0".into()));
        preferences.select(Camera, Some("external:camera".into()));
        preferences.select(Speaker, Some("USB output\n1".into()));
        assert_eq!(
            CallDevicePreferences::from_storage(Some(&preferences.storage_value())),
            preferences
        );
        preferences.select(Speaker, None);
        assert_eq!(preferences.selected(Speaker), None);
        assert_eq!(preferences.selected(Microphone), Some("coreaudio:入力%0"));
    }

    #[test]
    fn unknown_and_missing_storage_uses_system_defaults() {
        for value in [None, Some("2:mic:cam:out"), Some("1:mic:cam")] {
            assert_eq!(
                CallDevicePreferences::from_storage(value),
                CallDevicePreferences::default()
            );
        }
    }
}
