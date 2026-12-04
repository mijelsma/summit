use crate::SignInCapabilities;

/// Credential-free information proven while resolving a Matrix homeserver.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HomeserverDiscoveryResult {
    resolved_homeserver: String,
    supported_versions: Vec<String>,
    sign_in_capabilities: Option<SignInCapabilities>,
}

impl HomeserverDiscoveryResult {
    pub fn new(resolved_homeserver: String, supported_versions: Vec<String>) -> Self {
        Self {
            resolved_homeserver,
            supported_versions,
            sign_in_capabilities: None,
        }
    }

    pub fn with_sign_in_capabilities(mut self, capabilities: SignInCapabilities) -> Self {
        self.sign_in_capabilities = Some(capabilities);
        self
    }

    pub fn resolved_homeserver(&self) -> &str {
        &self.resolved_homeserver
    }

    pub fn supported_versions(&self) -> &[String] {
        &self.supported_versions
    }

    pub fn sign_in_capabilities(&self) -> Option<&SignInCapabilities> {
        self.sign_in_capabilities.as_ref()
    }
}
