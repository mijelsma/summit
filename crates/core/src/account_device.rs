use crate::{DeviceName, DeviceVerification, display_label::bounded_label};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccountDevice {
    identifier: String,
    name: Option<DeviceName>,
    current: bool,
    verification: DeviceVerification,
    last_active: Option<String>,
}

impl AccountDevice {
    pub fn new(
        identifier: &str,
        name: Option<&str>,
        current: bool,
        verification: DeviceVerification,
        last_active: Option<String>,
    ) -> Self {
        Self {
            identifier: identifier.to_owned(),
            name: name.and_then(DeviceName::from_server),
            current,
            verification,
            last_active,
        }
    }

    pub fn identifier(&self) -> &str {
        &self.identifier
    }

    pub fn display_identifier(&self) -> String {
        bounded_label(self.identifier(), 128).unwrap_or_else(|| "Unknown device ID".into())
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_ref().map(DeviceName::as_str)
    }

    pub fn rename(&mut self, name: DeviceName) {
        self.name = Some(name);
    }

    pub fn is_current(&self) -> bool {
        self.current
    }

    pub fn verification(&self) -> DeviceVerification {
        self.verification
    }

    pub fn last_active(&self) -> Option<&str> {
        self.last_active.as_deref()
    }
}
