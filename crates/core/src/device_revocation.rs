use crate::AuthenticatedAccount;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeviceRevocation {
    account: AuthenticatedAccount,
    current: String,
    target: String,
}

impl DeviceRevocation {
    pub fn new(account: AuthenticatedAccount, current: String, target: String) -> Option<Self> {
        if current == target || current.is_empty() || target.is_empty() {
            return None;
        }
        Some(Self {
            account,
            current,
            target,
        })
    }

    pub fn account(&self) -> &AuthenticatedAccount {
        &self.account
    }

    pub fn current(&self) -> &str {
        &self.current
    }

    pub fn target(&self) -> &str {
        &self.target
    }
}
