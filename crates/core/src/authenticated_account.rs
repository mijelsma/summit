#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct AuthenticatedAccount {
    user_id: String,
    homeserver: String,
}

impl AuthenticatedAccount {
    pub fn new(user_id: String, homeserver: String) -> Self {
        Self {
            user_id,
            homeserver,
        }
    }

    pub fn user_id(&self) -> &str {
        &self.user_id
    }

    pub fn homeserver(&self) -> &str {
        &self.homeserver
    }
}
