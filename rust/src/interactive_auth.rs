//! In-process lifecycle for interactive provider authentication.
//! This is NOT a credential verifier or authorization grant. A trusted
//! adapter must validate the provider response and the caller's authority
//! before recording verification or consuming a challenge. No secret,
//! provider token, password, OTP, URL or persistent resume data is stored.
use crate::dynamic_task::Role;
use rand::{rngs::OsRng, RngCore};
use std::{collections::HashMap, time::{Duration, Instant}};

const MAX_PENDING: usize = 128;
const MAX_TTL: Duration = Duration::from_secs(900);

/// Opaque identifier. Never use as an authentication bearer credential.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChallengeId([u8; 32]);

#[derive(Clone, PartialEq, Eq)]
pub struct Binding {
    principal: String,
    job: String,
    provider: String,
    role: Role,
}
impl Binding {
    pub fn new(principal: &str, job: &str, provider: &str, role: Role) -> Result<Self, Error> {
        fn valid(s: &str) -> bool {
            !s.is_empty() && s.len() <= 128 &&
                s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.:@-".contains(&b))
        }
        if ![principal, job, provider].into_iter().all(valid) {
            return Err(Error::InvalidBinding);
        }
        Ok(Self { principal: principal.into(), job: job.into(), provider: provider.into(), role })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State { WaitingForUser, ProviderVerified }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidBinding, InvalidLifetime, AlreadyPending, Capacity,
    RandomUnavailable, UnknownOrWrongBinding, Expired, InvalidTransition,
}
struct Entry { binding: Binding, deadline: Instant, state: State }

/// Volatile only. Restart invalidates all challenges; never restore a waiting
/// or verified challenge from a persisted scheduler checkpoint. External
/// synchronization and authenticated IPC are the responsibility of the caller.
#[derive(Default)]
pub struct Broker { entries: HashMap<ChallengeId, Entry> }

impl Broker {
    pub fn issue(&mut self, binding: Binding, ttl: Duration) -> Result<ChallengeId, Error> {
        if ttl.is_zero() || ttl > MAX_TTL { return Err(Error::InvalidLifetime); }
        let now = Instant::now();
        self.reap_at(now);
        if self.entries.values().any(|entry| entry.binding == binding) {
            return Err(Error::AlreadyPending);
        }
        if self.entries.len() >= MAX_PENDING { return Err(Error::Capacity); }
        let deadline = now.checked_add(ttl).ok_or(Error::InvalidLifetime)?;
        // Fail closed on entropy failure or collision. No predictable fallback.
        let mut bytes = [0; 32];
        let mut rng = OsRng;
        rng.try_fill_bytes(&mut bytes).map_err(|_| Error::RandomUnavailable)?;
        let id = ChallengeId(bytes);
        if self.entries.contains_key(&id) { return Err(Error::RandomUnavailable); }
        self.entries.insert(id, Entry { binding, deadline, state: State::WaitingForUser });
        Ok(id)
    }

    fn checked(&self, id: ChallengeId, binding: &Binding) -> Result<&Entry, Error> {
        let entry = self.entries.get(&id).ok_or(Error::UnknownOrWrongBinding)?;
        if &entry.binding != binding { return Err(Error::UnknownOrWrongBinding); }
        if Instant::now() >= entry.deadline { return Err(Error::Expired); }
        Ok(entry)
    }

    pub fn status(&self, id: ChallengeId, binding: &Binding) -> Result<State, Error> {
        Ok(self.checked(id, binding)?.state)
    }

    /// Trusted provider-adapter callback ONLY after independent validation of
    /// the provider response, exact transaction and authenticated principal.
    /// This method does not perform that validation itself.
    pub fn record_provider_verified(&mut self, id: ChallengeId, binding: &Binding) -> Result<(), Error> {
        if self.checked(id, binding)?.state != State::WaitingForUser {
            return Err(Error::InvalidTransition);
        }
        self.entries.get_mut(&id).ok_or(Error::UnknownOrWrongBinding)?.state = State::ProviderVerified;
        Ok(())
    }

    /// Consume bookkeeping once before continuing an independently authorized
    /// operation. No credentials, permissions or transferable grant returned.
    pub fn consume(&mut self, id: ChallengeId, binding: &Binding) -> Result<(), Error> {
        if self.checked(id, binding)?.state != State::ProviderVerified {
            return Err(Error::InvalidTransition);
        }
        self.entries.remove(&id);
        Ok(())
    }

    pub fn cancel(&mut self, id: ChallengeId, binding: &Binding) -> Result<(), Error> {
        self.checked(id, binding)?;
        self.entries.remove(&id);
        Ok(())
    }

    fn reap_at(&mut self, now: Instant) -> usize {
        let before = self.entries.len();
        self.entries.retain(|_, entry| entry.deadline > now);
        before - self.entries.len()
    }

    pub fn reap_expired(&mut self) -> usize { self.reap_at(Instant::now()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn binding(job: &str) -> Binding {
        Binding::new("principal", job, "github", Role::BackupInput).unwrap()
    }
    const TTL: Duration = Duration::from_secs(60);

    #[test]
    fn verified_lifecycle_is_single_use() {
        let mut broker = Broker::default();
        let b = binding("job");
        let id = broker.issue(b.clone(), TTL).unwrap();
        assert_eq!(broker.status(id, &b), Ok(State::WaitingForUser));
        assert_eq!(broker.consume(id, &b), Err(Error::InvalidTransition));
        broker.record_provider_verified(id, &b).unwrap();
        assert_eq!(broker.status(id, &b), Ok(State::ProviderVerified));
        assert_eq!(broker.record_provider_verified(id, &b), Err(Error::InvalidTransition));
        broker.consume(id, &b).unwrap();
        assert_eq!(broker.consume(id, &b), Err(Error::UnknownOrWrongBinding));
    }

    #[test]
    fn all_four_binding_dimensions_are_required() {
        let mut broker = Broker::default();
        let b = binding("job");
        let id = broker.issue(b.clone(), TTL).unwrap();
        for other in [
            Binding::new("other", "job", "github", Role::BackupInput).unwrap(),
            binding("other"),
            Binding::new("principal", "job", "dropbox", Role::BackupInput).unwrap(),
            Binding::new("principal", "job", "github", Role::RestoreOutput).unwrap(),
        ] {
            assert_eq!(broker.status(id, &other), Err(Error::UnknownOrWrongBinding));
            assert_eq!(broker.record_provider_verified(id, &other), Err(Error::UnknownOrWrongBinding));
            assert_eq!(broker.cancel(id, &other), Err(Error::UnknownOrWrongBinding));
            assert_eq!(broker.consume(id, &other), Err(Error::UnknownOrWrongBinding));
        }
        assert_eq!(broker.status(id, &b), Ok(State::WaitingForUser));
    }

    #[test]
    fn cancellation_and_restart_invalidate_challenges() {
        let mut broker = Broker::default();
        let b = binding("job");
        let id = broker.issue(b.clone(), TTL).unwrap();
        broker.record_provider_verified(id, &b).unwrap();
        broker.cancel(id, &b).unwrap();
        assert_eq!(broker.consume(id, &b), Err(Error::UnknownOrWrongBinding));
        let next = broker.issue(b.clone(), TTL).unwrap();
        let mut restarted = Broker::default();
        assert_eq!(restarted.record_provider_verified(next, &b), Err(Error::UnknownOrWrongBinding));
    }

    #[test]
    fn expiry_applies_after_provider_verification_as_well() {
        let mut broker = Broker::default();
        let b = binding("job");
        for verified in [false, true] {
            let id = broker.issue(b.clone(), TTL).unwrap();
            if verified { broker.record_provider_verified(id, &b).unwrap(); }
            broker.entries.get_mut(&id).unwrap().deadline = Instant::now();
            assert_eq!(broker.status(id, &b), Err(Error::Expired));
            assert_eq!(broker.record_provider_verified(id, &b), Err(Error::Expired));
            assert_eq!(broker.consume(id, &b), Err(Error::Expired));
            assert_eq!(broker.reap_expired(), 1);
            assert_eq!(broker.status(id, &b), Err(Error::UnknownOrWrongBinding));
        }
    }

    #[test]
    fn invalid_input_and_duplicate_waits_are_denied() {
        assert!(matches!(Binding::new("", "job", "github", Role::BackupInput), Err(Error::InvalidBinding)));
        assert!(matches!(Binding::new("principal", "job\n", "github", Role::BackupInput), Err(Error::InvalidBinding)));
        let mut broker = Broker::default();
        let b = binding("job");
        assert!(matches!(broker.issue(b.clone(), Duration::ZERO), Err(Error::InvalidLifetime)));
        assert!(matches!(broker.issue(b.clone(), MAX_TTL + TTL), Err(Error::InvalidLifetime)));
        broker.issue(b.clone(), TTL).unwrap();
        assert!(matches!(broker.issue(b, TTL), Err(Error::AlreadyPending)));
    }

    #[test]
    fn bounded_capacity_and_reclamation() {
        let mut broker = Broker::default();
        for i in 0..MAX_PENDING { broker.issue(binding(&format!("job-{i}")), TTL).unwrap(); }
        assert!(matches!(broker.issue(binding("extra"), TTL), Err(Error::Capacity)));
        for entry in broker.entries.values_mut() { entry.deadline = Instant::now(); }
        assert_eq!(broker.reap_expired(), MAX_PENDING);
        assert!(broker.issue(binding("extra"), TTL).is_ok());
    }
}
