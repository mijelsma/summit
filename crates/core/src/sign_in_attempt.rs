use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

/// Coordinates cancellation with the point at which a sign-in starts saving
/// the account or replaces the application's browser page for SSO.
#[derive(Clone, Default)]
pub struct SignInAttempt(Arc<AtomicU8>);

#[repr(u8)]
enum Phase {
    Pending = 0,
    Cancelled,
    Committing,
}

impl SignInAttempt {
    /// Once the adapter claims the commit, the caller must await its result.
    pub fn try_cancel(&self) -> bool {
        self.transition_pending(Phase::Cancelled)
    }

    /// The adapter must claim the commit before making a durable change.
    pub fn try_commit(&self) -> bool {
        self.transition_pending(Phase::Committing)
    }

    fn transition_pending(&self, phase: Phase) -> bool {
        self.0
            .compare_exchange(
                Phase::Pending as u8,
                phase as u8,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_side_can_claim_the_pending_sign_in() {
        let cancelled = SignInAttempt::default();
        assert!(cancelled.try_cancel());
        assert!(!cancelled.try_commit());

        let committing = SignInAttempt::default();
        assert!(committing.try_commit());
        assert!(!committing.try_cancel());
    }
}
