use crate::{PasswordSignInError, SignInAttempt};
use zeroize::Zeroizing;

/// Credentials for one password sign-in attempt.
///
/// This type deliberately has no `Debug` implementation so accidental logging
/// cannot expose the password through ordinary diagnostic formatting.
pub struct PasswordSignInRequest {
    homeserver: String,
    username: String,
    password: Zeroizing<String>,
    attempt: SignInAttempt,
}

impl PasswordSignInRequest {
    pub fn new(
        homeserver: String,
        username: String,
        password: String,
    ) -> Result<Self, PasswordSignInError> {
        let username = username.trim().to_owned();
        if homeserver.trim().is_empty() || username.is_empty() || password.is_empty() {
            return Err(PasswordSignInError::MissingCredentials);
        }

        Ok(Self {
            homeserver,
            username,
            password: Zeroizing::new(password),
            attempt: SignInAttempt::default(),
        })
    }

    pub fn attempt(&self) -> &SignInAttempt {
        &self.attempt
    }

    pub fn into_parts(self) -> (String, String, Zeroizing<String>) {
        (self.homeserver, self.username, self.password)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_missing_credentials_before_an_adapter_is_called() {
        for (homeserver, username, password) in [
            ("", "alice", "test-only-password"),
            ("https://matrix.example.org", "  ", "test-only-password"),
            ("https://matrix.example.org", "alice", ""),
        ] {
            assert_eq!(
                PasswordSignInRequest::new(homeserver.into(), username.into(), password.into())
                    .err(),
                Some(PasswordSignInError::MissingCredentials),
            );
        }
    }

    #[test]
    fn trims_the_user_identifier_without_changing_the_password() {
        let request = PasswordSignInRequest::new(
            "https://matrix.example.org".into(),
            "  alice  ".into(),
            "  password with spaces  ".into(),
        )
        .expect("complete credentials should be accepted");

        let (homeserver, username, password) = request.into_parts();
        assert_eq!(homeserver, "https://matrix.example.org");
        assert_eq!(username, "alice");
        assert!(password.starts_with("  "));
        assert!(password.ends_with("  "));
    }
}
