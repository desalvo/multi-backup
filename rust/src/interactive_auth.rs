//! In-process lifecycle for interactive provider authentication.
//! This is NOT a credential verifier or authorization grant. A trusted
//! adapter must validate the provider response and the caller's authority
//! before recording verification or consuming a challenge. No secret,
//! provider token, password, OTP, URL or persistent resume data is stored.
//! OAuth PKCE verifiers are transient, zeroized on drop and never persisted.
use crate::dynamic_task::Role;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use ring::hmac;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;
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
    InvalidCallbackState,
}
struct Entry {
    binding: Binding, deadline: Instant, state: State, oauth: Option<OAuthPhase>,
}
const STATE_CONTEXT: &[u8] = b"multi-backup-oauth-state-v1";

/// Authorization request parameters safe to send to the provider's approved
/// HTTPS authorization endpoint. This does not select or validate endpoints.
pub struct OAuthStart {
    pub id: ChallengeId,
    pub state: String,
    pub code_challenge: String,
}
struct OAuthPending {
    state_key: hmac::Key,
    verifier: Zeroizing<String>,
}
enum OAuthPhase { Awaiting(OAuthPending), CallbackClaimed }
fn random_32() -> Result<Zeroizing<[u8; 32]>, Error> {
    let mut bytes = Zeroizing::new([0; 32]);
    OsRng.try_fill_bytes(&mut bytes[..]).map_err(|_| Error::RandomUnavailable)?;
    Ok(bytes)
}
fn challenge_s256(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}
impl OAuthPending {
    fn new() -> Result<Self, Error> {
        let state_key = hmac::Key::new(hmac::HMAC_SHA256, &random_32()?[..]);
        let verifier = Zeroizing::new(URL_SAFE_NO_PAD.encode(&random_32()?[..]));
        Ok(Self { state_key, verifier })
    }
    fn state(&self) -> String {
        URL_SAFE_NO_PAD.encode(hmac::sign(&self.state_key, STATE_CONTEXT).as_ref())
    }
    fn verify_state(&self, state: &str) -> Result<(), Error> {
        if state.len() != 43 { return Err(Error::InvalidCallbackState); }
        let bytes = URL_SAFE_NO_PAD.decode(state).map_err(|_| Error::InvalidCallbackState)?;
        hmac::verify(&self.state_key, STATE_CONTEXT, &bytes)
            .map_err(|_| Error::InvalidCallbackState)
    }
}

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
        self.entries.insert(id, Entry { binding, deadline, state: State::WaitingForUser, oauth: None });
        Ok(id)
    }

    /// Start an OAuth authorization-code flow with independent state and S256
    /// PKCE entropy. A trusted adapter must use registered redirects, an
    /// approved provider endpoint and validate issuer/token response.
    pub fn issue_oauth(&mut self, binding: Binding, ttl: Duration) -> Result<OAuthStart, Error> {
        let pending = OAuthPending::new()?;
        let state = pending.state();
        let code_challenge = challenge_s256(&pending.verifier);
        let id = self.issue(binding, ttl)?;
        self.entries.get_mut(&id).ok_or(Error::UnknownOrWrongBinding)?.oauth =
            Some(OAuthPhase::Awaiting(pending));
        Ok(OAuthStart { id, state, code_challenge })
    }

    /// Validate callback correlation and release the verifier exactly once to
    /// the trusted adapter for token exchange. Does not verify a token or
    /// authorize a job. A failed exchange requires a new challenge; never
    /// reissue the verifier or retry the callback.
    pub fn claim_oauth_callback(&mut self, id: ChallengeId, binding: &Binding, state: &str)
        -> Result<Zeroizing<String>, Error> {
        let entry = self.checked(id, binding)?;
        if entry.state != State::WaitingForUser { return Err(Error::InvalidTransition); }
        match &entry.oauth {
            Some(OAuthPhase::Awaiting(pending)) => pending.verify_state(state)?,
            _ => return Err(Error::InvalidTransition),
        }
        let entry = self.entries.get_mut(&id).ok_or(Error::UnknownOrWrongBinding)?;
        match entry.oauth.replace(OAuthPhase::CallbackClaimed) {
            Some(OAuthPhase::Awaiting(pending)) => Ok(pending.verifier),
            _ => Err(Error::InvalidTransition),
        }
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
        let entry = self.checked(id, binding)?;
        if entry.state != State::WaitingForUser || matches!(&entry.oauth, Some(OAuthPhase::Awaiting(_))) {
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
    #[test]
    fn pkce_rfc7636_s256_vector() {
        assert_eq!(challenge_s256("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }

    #[test]
    fn oauth_callback_requires_exact_binding_state_and_one_use() {
        let mut broker = Broker::default();
        let b = binding("job");
        let flow = broker.issue_oauth(b.clone(), TTL).unwrap();
        assert_eq!(flow.state.len(), 43);
        assert_eq!(flow.code_challenge.len(), 43);
        assert_eq!(broker.record_provider_verified(flow.id, &b), Err(Error::InvalidTransition));
        assert!(matches!(broker.claim_oauth_callback(flow.id, &binding("other"), &flow.state), Err(Error::UnknownOrWrongBinding)));
        assert!(matches!(broker.claim_oauth_callback(flow.id, &b, "wrong"), Err(Error::InvalidCallbackState)));
        assert!(matches!(broker.claim_oauth_callback(flow.id, &b, &"A".repeat(43)), Err(Error::InvalidCallbackState)));
        let verifier = broker.claim_oauth_callback(flow.id, &b, &flow.state).unwrap();
        assert_eq!(challenge_s256(&verifier), flow.code_challenge);
        assert!(matches!(broker.claim_oauth_callback(flow.id, &b, &flow.state), Err(Error::InvalidTransition)));
        assert_eq!(broker.consume(flow.id, &b), Err(Error::InvalidTransition));
        broker.record_provider_verified(flow.id, &b).unwrap();
        broker.consume(flow.id, &b).unwrap();
    }

    #[test]
    fn independent_oauth_transactions_and_expiry() {
        let mut broker = Broker::default();
        let a = binding("a");
        let b = binding("b");
        let first = broker.issue_oauth(a.clone(), TTL).unwrap();
        let second = broker.issue_oauth(b.clone(), TTL).unwrap();
        assert_ne!(first.state, second.state);
        assert_ne!(first.code_challenge, second.code_challenge);
        assert!(matches!(broker.claim_oauth_callback(second.id, &b, &first.state), Err(Error::InvalidCallbackState)));
        broker.entries.get_mut(&first.id).unwrap().deadline = Instant::now();
        assert!(matches!(broker.claim_oauth_callback(first.id, &a, &first.state), Err(Error::Expired)));
        broker.cancel(second.id, &b).unwrap();
        assert!(matches!(broker.claim_oauth_callback(second.id, &b, &second.state), Err(Error::UnknownOrWrongBinding)));
    }

    #[test]
    fn generic_challenge_cannot_supply_oauth_verifier() {
        let mut broker = Broker::default();
        let b = binding("job");
        let id = broker.issue(b.clone(), TTL).unwrap();
        assert!(matches!(broker.claim_oauth_callback(id, &b, &"A".repeat(43)), Err(Error::InvalidTransition)));
    }

}
