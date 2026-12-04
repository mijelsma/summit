use std::collections::HashSet;

use matrix_sdk::{
    Client, ClientBuildError, ruma::api::client::session::get_login_types::v3::LoginType,
};
use matrix_workspace_core::{SignInCapabilities, SignInProvider};
use thiserror::Error;

use crate::homeserver_input::validate_homeserver_input;

/// Credential-free information proven while resolving a Matrix homeserver.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HomeserverProbeResult {
    resolved_homeserver: String,
    supported_versions: Vec<String>,
    sign_in_capabilities: Option<SignInCapabilities>,
}

impl HomeserverProbeResult {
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

/// A safe, user-facing category for homeserver discovery failures.
///
/// The SDK error is deliberately not retained because request errors may contain
/// the supplied URL. This boundary must never echo accidental URL credentials.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum HomeserverProbeError {
    #[error("enter a valid Matrix server name or HTTPS homeserver URL")]
    InvalidInput,
    #[error("the Matrix homeserver could not be discovered")]
    DiscoveryFailed,
    #[error("the Matrix homeserver could not be reached")]
    ConnectionFailed,
    #[error("the server did not return valid Matrix protocol versions")]
    UnsupportedServer,
}

/// Resolves and validates a Matrix homeserver without authenticating a user.
pub async fn probe_homeserver(input: &str) -> Result<HomeserverProbeResult, HomeserverProbeError> {
    let server =
        validate_homeserver_input(input).map_err(|_| HomeserverProbeError::InvalidInput)?;
    let client = Client::builder()
        .server_name_or_homeserver_url(server)
        .build()
        .await
        .map_err(classify_build_error)?;
    let supported = client
        .supported_versions()
        .await
        .map_err(|_| HomeserverProbeError::UnsupportedServer)?;
    let sign_in_capabilities = client
        .matrix_auth()
        .get_login_types()
        .await
        .ok()
        .map(|response| sign_in_capabilities(response.flows));

    Ok(HomeserverProbeResult {
        resolved_homeserver: client.homeserver().to_string(),
        supported_versions: supported
            .versions
            .iter()
            .map(|version| version.as_str().unwrap_or("v1.0").to_owned())
            .collect(),
        sign_in_capabilities,
    })
}

fn sign_in_capabilities(flows: Vec<LoginType>) -> SignInCapabilities {
    let mut password_supported = false;
    let mut sso_supported = false;
    let mut identity_providers = Vec::new();
    let mut identity_provider_ids = HashSet::new();
    let mut unsupported_flows_advertised = false;

    for flow in flows {
        match flow {
            LoginType::Password(_) => password_supported = true,
            LoginType::Sso(sso) => {
                sso_supported = true;
                identity_providers.extend(sso.identity_providers.into_iter().filter_map(
                    |provider| {
                        identity_provider_ids
                            .insert(provider.id.clone())
                            .then(|| SignInProvider::new(provider.id, provider.name))
                    },
                ));
            }
            LoginType::Token(_) | LoginType::ApplicationService(_) => {
                unsupported_flows_advertised = true;
            }
            _ => unsupported_flows_advertised = true,
        }
    }

    SignInCapabilities::new(
        password_supported,
        sso_supported,
        identity_providers,
        unsupported_flows_advertised,
    )
}

fn classify_build_error(error: ClientBuildError) -> HomeserverProbeError {
    match error {
        ClientBuildError::MissingHomeserver
        | ClientBuildError::InvalidServerName
        | ClientBuildError::WellKnownLookupDisabled
        | ClientBuildError::Url(_) => HomeserverProbeError::InvalidInput,
        ClientBuildError::AutoDiscovery(_) => HomeserverProbeError::DiscoveryFailed,
        ClientBuildError::Http(_) => HomeserverProbeError::ConnectionFailed,
        _ => HomeserverProbeError::UnsupportedServer,
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use std::net::TcpListener;

    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{method, path},
    };

    use super::*;

    #[tokio::test]
    async fn probes_a_direct_homeserver_url() {
        let homeserver = matrix_homeserver().await;

        let result = probe_homeserver(&homeserver.uri())
            .await
            .expect("mock homeserver should be valid");

        assert_eq!(
            result.resolved_homeserver().trim_end_matches('/'),
            homeserver.uri()
        );
        assert_eq!(result.supported_versions(), ["v1.1", "v1.11"]);
        let capabilities = result
            .sign_in_capabilities()
            .expect("login methods should be returned");
        assert!(capabilities.password_supported());
        assert!(capabilities.sso_supported());
        assert_eq!(
            capabilities.identity_providers(),
            [SignInProvider::new("gitlab".into(), "GitLab".into())]
        );
    }

    #[tokio::test]
    async fn follows_well_known_delegation() {
        let server_name = MockServer::start().await;
        let homeserver = matrix_homeserver().await;
        Mock::given(method("GET"))
            .and(path("/.well-known/matrix/client"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                format!(
                    r#"{{"m.homeserver":{{"base_url":"{}"}}}}"#,
                    homeserver.uri()
                ),
                "application/json",
            ))
            .mount(&server_name)
            .await;

        let result = probe_homeserver(&server_name.uri())
            .await
            .expect("well-known delegation should resolve");

        assert_eq!(
            result.resolved_homeserver().trim_end_matches('/'),
            homeserver.uri()
        );
    }

    #[tokio::test]
    async fn rejects_malformed_and_secret_bearing_input() {
        for input in [
            "not a server name!",
            "https://user:password@example.com",
            "https://example.com/path",
            "http://example.com",
        ] {
            assert_eq!(
                probe_homeserver(input).await,
                Err(HomeserverProbeError::InvalidInput)
            );
        }
    }

    #[tokio::test]
    async fn classifies_an_unreachable_server_without_echoing_its_url() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind unused test port");
        let address = listener.local_addr().expect("read test port");
        drop(listener);

        let error = probe_homeserver(&format!("http://{address}"))
            .await
            .expect_err("closed local port should be unreachable");

        assert_eq!(error, HomeserverProbeError::ConnectionFailed);
        assert_eq!(
            error.to_string(),
            "the Matrix homeserver could not be reached"
        );
    }

    #[tokio::test]
    async fn keeps_custom_only_login_flows_explicit() {
        let homeserver = matrix_homeserver_with_login_response(
            200,
            r#"{"flows":[{"type":"com.example.passkey"}]}"#,
        )
        .await;

        let result = probe_homeserver(&homeserver.uri())
            .await
            .expect("homeserver should remain available");
        let capabilities = result
            .sign_in_capabilities()
            .expect("custom login response should be represented");

        assert!(!capabilities.has_supported_method());
        assert!(capabilities.unsupported_flows_advertised());
    }

    #[tokio::test]
    async fn keeps_the_server_available_when_login_methods_cannot_be_loaded() {
        let homeserver = matrix_homeserver_with_login_response(400, r#"{}"#).await;

        let result = probe_homeserver(&homeserver.uri())
            .await
            .expect("login discovery failure must not hide server availability");

        assert_eq!(result.sign_in_capabilities(), None);
    }

    async fn matrix_homeserver() -> MockServer {
        matrix_homeserver_with_login_response(
            200,
            r#"{"flows":[{"type":"m.login.password"},{"type":"m.login.sso","identity_providers":[{"id":"gitlab","name":"GitLab"}]}]}"#,
        )
        .await
    }

    async fn matrix_homeserver_with_login_response(
        status: u16,
        login_response: &'static str,
    ) -> MockServer {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/_matrix/client/versions"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"{"versions":["v1.1","v1.11"],"unstable_features":{}}"#,
                "application/json",
            ))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/login"))
            .respond_with(
                ResponseTemplate::new(status).set_body_raw(login_response, "application/json"),
            )
            .mount(&server)
            .await;
        server
    }
}
