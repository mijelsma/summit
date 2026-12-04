use crate::AuthenticatedAccount;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RetainedMatrixAccount {
    key: String,
    identity: Option<AuthenticatedAccount>,
}

impl RetainedMatrixAccount {
    pub fn new(key: String, identity: Option<AuthenticatedAccount>) -> Self {
        Self { key, identity }
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn identity(&self) -> Option<&AuthenticatedAccount> {
        self.identity.as_ref()
    }
}
