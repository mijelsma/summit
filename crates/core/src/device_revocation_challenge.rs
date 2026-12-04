use zeroize::Zeroizing;

use crate::DeviceRevocation;

/// An in-memory authorization challenge bound to one target and one signed-in device.
/// The session and its browser URL carry temporary authorization material.
#[derive(Clone)]
pub struct DeviceRevocationChallenge {
    revocation: DeviceRevocation,
    session: Zeroizing<String>,
    browser: Option<Zeroizing<String>>,
    password: bool,
}

impl DeviceRevocationChallenge {
    pub fn new(
        revocation: DeviceRevocation,
        session: String,
        browser: Option<String>,
        password: bool,
    ) -> Self {
        Self {
            revocation,
            session: Zeroizing::new(session),
            browser: browser.map(Zeroizing::new),
            password,
        }
    }

    pub fn revocation(&self) -> &DeviceRevocation {
        &self.revocation
    }

    pub fn session(&self) -> &str {
        &self.session
    }

    pub fn browser_url(&self) -> Option<&str> {
        self.browser.as_ref().map(|url| url.as_str())
    }

    pub fn password_supported(&self) -> bool {
        self.password
    }
}
