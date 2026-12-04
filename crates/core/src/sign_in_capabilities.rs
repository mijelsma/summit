use crate::SignInProvider;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SignInCapabilities {
    password_supported: bool,
    sso_supported: bool,
    identity_providers: Vec<SignInProvider>,
    unsupported_flows_advertised: bool,
}

impl SignInCapabilities {
    pub fn new(
        password_supported: bool,
        sso_supported: bool,
        identity_providers: Vec<SignInProvider>,
        unsupported_flows_advertised: bool,
    ) -> Self {
        Self {
            password_supported,
            sso_supported: sso_supported || !identity_providers.is_empty(),
            identity_providers,
            unsupported_flows_advertised,
        }
    }

    pub fn password_supported(&self) -> bool {
        self.password_supported
    }

    pub fn sso_supported(&self) -> bool {
        self.sso_supported
    }

    pub fn identity_providers(&self) -> &[SignInProvider] {
        &self.identity_providers
    }

    pub fn unsupported_flows_advertised(&self) -> bool {
        self.unsupported_flows_advertised
    }

    pub fn has_supported_method(&self) -> bool {
        self.password_supported || self.sso_supported
    }
}
