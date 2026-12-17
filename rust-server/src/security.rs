//! Public security primitives; no vault topology, key or trust material here.
//! Protected deployments require a separate mutual-TLS gateway and offline
//! recovery authorization. A reverse proxy MUST strip all client-supplied
//! X-Multi-Backup-Private-Gate headers before injecting its own credential.
use axum::{
    extract::{Request, State},
    http::{HeaderMap, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use std::{collections::HashSet, env, path::Path, sync::Arc};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;
use super::AppState;

#[derive(Clone)]
pub struct SecurityPolicy {
    hardened: bool,
    gate: Option<Arc<Zeroizing<Vec<u8>>>>,
    recovery: Option<Arc<Zeroizing<Vec<u8>>>>,
    readers: HashSet<String>,
}

type ErrBox = Box<dyn std::error::Error + Send + Sync>;
fn read_token(path: &Path) -> Result<Arc<Zeroizing<Vec<u8>>>, ErrBox> {
    let mut data = Zeroizing::new(
        multi_backup_core::protected_config::read_projected_service_secret(path,256)?);
    while data.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {data.pop();}
    if data.len() != 64 || !data.iter().all(|b| b.is_ascii_hexdigit()) {
        return Err("Expected a 64-hex-character random secret".into());
    }
    Ok(Arc::new(data))
}
// Startup configuration is a security boundary, not a convenience default.
// A protected deployment needs two genuinely independent credentials and
// must never silently fall back to the local development security profile.
fn validate_boundary(
    hardened: bool, origin: &str,
    gate: &Option<Arc<Zeroizing<Vec<u8>>>>,
    recovery: &Option<Arc<Zeroizing<Vec<u8>>>>,
) -> Result<(), ErrBox> {
    if !hardened {
        if origin != "http://127.0.0.1:8080" {
            return Err("Non-loopback origins require hardened mode".into());
        }
        return Ok(());
    }
    if !origin.starts_with("https://") {
        return Err("Hardened mode requires a verified HTTPS public origin".into());
    }
    let (Some(gateway), Some(approval)) = (gate, recovery) else {
        return Err("Hardened mode requires separate private-gate and recovery secrets".into());
    };
    // Both files are validated 64-byte hexadecimal tokens by read_token.
    // Using the same value in two files must not create false independence.
    if gateway.as_slice().ct_eq(approval.as_slice()).unwrap_u8() == 1 {
        return Err("Private gateway and recovery credentials must differ".into());
    }
    Ok(())
}

fn env_enabled(key: &str) -> Result<bool, ErrBox> {
    match env::var(key).as_deref() {
        Ok("true"|"1") => Ok(true),
        Ok("false"|"0") | Err(env::VarError::NotPresent) => Ok(false),
        _ => Err(format!("Invalid boolean setting {key}").into())
    }
}
impl SecurityPolicy {
    pub fn from_env(origin: &str) -> Result<Self, ErrBox> {
        let hardened = env_enabled("MULTI_BACKUP_HARDENED_MODE")?;
        let gate = env::var_os("MULTI_BACKUP_PRIVATE_GATE_SECRET_FILE")
            .map(|p|read_token(Path::new(&p))).transpose()?;
        let recovery = env::var_os("MULTI_BACKUP_RECOVERY_SECRET_FILE")
            .map(|p|read_token(Path::new(&p))).transpose()?;
        validate_boundary(hardened, origin, &gate, &recovery)?;
        let raw = env::var("MULTI_BACKUP_AUTHORIZED_READERS").unwrap_or_default();
        if raw.len() > 16*1024 {return Err("Reader list is oversized".into());}
        let readers: HashSet<_> = raw.split(',').map(str::trim)
            .filter(|v|!v.is_empty()).map(str::to_owned).collect();
        if readers.iter().any(|v| v.len()>256 || v.chars().any(char::is_control) ||
            !(v.starts_with("oidc:")||v.starts_with("ldap:"))) {
            return Err("Reader identities must be explicit oidc:/ldap: subjects".into());
        }
        Ok(Self{hardened,gate,recovery,readers})
    }
    fn match_header(value: Option<&axum::http::HeaderValue>,
                    secret: &Option<Arc<Zeroizing<Vec<u8>>>>, default:bool) -> bool {
        let Some(key)=secret else {return default;};
        let Some(v)=value else {return false;};
        let bytes=v.as_bytes();
        if bytes.len()!=key.len(){return false;}
        bytes.ct_eq(key.as_slice()).unwrap_u8()==1
    }
    pub fn gateway_ok(&self, headers:&HeaderMap)->bool {
        Self::match_header(headers.get("x-multi-backup-private-gate"),
                           &self.gate,!self.hardened)
    }
    pub fn recovery_ok(&self, headers:&HeaderMap)->bool {
        Self::match_header(headers.get("x-multi-backup-recovery-authorization"),
                           &self.recovery,!self.hardened)
    }
    pub fn can_browse(&self, user:&str, administrator:&str)->bool {
        user==administrator || self.readers.contains(user)
    }
    pub fn can_restore(&self, user:&str, administrator:&str)->bool {
        user==administrator
    }
    pub fn hardened(&self)->bool {self.hardened}
    pub fn private_gate_enabled(&self)->bool {self.gate.is_some()}
    pub fn approval_enabled(&self)->bool {self.recovery.is_some()}
}
fn agent_route(path: &str) -> bool {
    matches!(path, "/api/agents/poll" | "/api/agents/policy" | "/api/agents/upload")
        || path == multi_backup_core::agent_protocol::copy::ROUTE
}

fn trusted_agent_proxy(origin: &str, secret: Option<&str>, headers: &HeaderMap) -> bool {
    let Some(secret) = secret else { return false; };
    let keys = headers.get_all("x-mb-trusted-https-proxy");
    let protocols = headers.get_all("x-forwarded-proto");
    let mut keys = keys.iter();
    let mut protocols = protocols.iter();
    let Some(key) = keys.next() else { return false; };
    origin.starts_with("https://") && secret.len() >= 64
        && keys.next().is_none() && protocols.next().is_some_and(|p| p.as_bytes() == b"https")
        && protocols.next().is_none() && key.as_bytes().ct_eq(secret.as_bytes()).unwrap_u8() == 1
}

pub async fn enforce_gateway(State(state):State<AppState>,request:Request,next:Next)->Response {
    // Only a liveness endpoint is exempt; ingress MUST NOT publish it.
    if request.uri().path()=="/healthz" || request.uri().path()=="/readyz" {
        return next.run(request).await;
    }
    // Agent transport is isolated from browser sessions. The ingress MUST
    // inject a 64+ character private secret over a trusted pod network after
    // validating the public TLS connection. The agent has its own bearer +
    // approved Ed25519 proof. Without both, fail closed, not an exemption.
    if agent_route(request.uri().path()) {
        if !trusted_agent_proxy(&state.0.origin,
            state.0.agent_proxy_key.as_ref().map(|secret| secret.as_str()), request.headers()) {
            return StatusCode::NOT_FOUND.into_response();
        }
        return next.run(request).await;
    }
    if !state.0.security.gateway_ok(request.headers()) {
        // Do not reveal whether this is an authentication or a vault endpoint.
        return StatusCode::NOT_FOUND.into_response();
    }
    next.run(request).await
}
#[cfg(test)]
mod tests {
    use super::*;
    fn policy(hardened:bool)->SecurityPolicy {
        SecurityPolicy{
            hardened,
            gate:Some(Arc::new(Zeroizing::new(vec![b'a';64]))),
            recovery:Some(Arc::new(Zeroizing::new(vec![b'b';64]))),
            readers:HashSet::from(["oidc:reader-123".into()])
        }
    }
    #[test]
    fn copy_check_requires_single_trusted_https_proxy_headers() {
        for route in ["/api/agents/reconcile", "/api/agents/poll", "/api/agents/policy", "/api/agents/upload"] {
            assert!(agent_route(route));
        }
        assert!(!agent_route("/api/agents/admin/list"));
        assert!(!agent_route("/api/agents/reconcile/other"));
        let origin = "https://backup.example.org";
        let key = "a".repeat(64);
        let mut h = HeaderMap::new();
        let ok = |headers: &HeaderMap| trusted_agent_proxy(origin, Some(&key), headers);
        assert!(!ok(&h));
        h.insert("x-mb-trusted-https-proxy", key.parse().unwrap());
        assert!(!ok(&h));
        h.insert("x-forwarded-proto", "https".parse().unwrap());
        assert!(ok(&h));
        assert!(!trusted_agent_proxy(origin, None, &h));
        assert!(!trusted_agent_proxy(origin, Some(&"b".repeat(64)), &h));
        assert!(!trusted_agent_proxy("http://127.0.0.1", Some(&key), &h));
        h.append("x-forwarded-proto", "http".parse().unwrap());
        assert!(!ok(&h));
        h.insert("x-forwarded-proto", "https".parse().unwrap());
        h.append("x-mb-trusted-https-proxy", key.parse().unwrap());
        assert!(!ok(&h));
    }

    #[test]
    fn public_origin_never_silently_disables_the_private_gateway() {
        let p=policy(true);
        assert!(validate_boundary(true,"https://backup.example.org",&p.gate,&p.recovery).is_ok());
        assert!(validate_boundary(false,"https://backup.example.org",&p.gate,&p.recovery).is_err());
        assert!(validate_boundary(false,"http://0.0.0.0:8080",&p.gate,&p.recovery).is_err());
        assert!(validate_boundary(false,"http://127.0.0.1:8080",&None,&None).is_ok());
        assert!(validate_boundary(true,"http://127.0.0.1:8080",&p.gate,&p.recovery).is_err());
    }
    #[test]
    fn hardened_mode_requires_two_independent_nonmissing_secrets() {
        let p=policy(true);
        assert!(validate_boundary(true,"https://backup.example.org",&None,&p.recovery).is_err());
        assert!(validate_boundary(true,"https://backup.example.org",&p.gate,&None).is_err());
        let identical=p.gate.clone();
        assert!(validate_boundary(true,"https://backup.example.org",&p.gate,&identical).is_err());
    }
    #[test]
    fn rejects_missing_wrong_or_short_gateway_token() {
        let secured=policy(true);
        let mut h=HeaderMap::new();
        assert!(!secured.gateway_ok(&h));
        h.insert("x-multi-backup-private-gate","wrong".parse().unwrap());
        assert!(!secured.gateway_ok(&h));
        h.insert("x-multi-backup-private-gate","a".repeat(64).parse().unwrap());
        assert!(secured.gateway_ok(&h));
        h.insert("x-multi-backup-private-gate","a".repeat(63).parse().unwrap());
        assert!(!secured.gateway_ok(&h));
        assert!(!secured.recovery_ok(&h));
    }
    #[test]
    fn recovery_requires_separate_permission() {
        let p=policy(true);
        let mut h=HeaderMap::new();
        h.insert("x-multi-backup-private-gate","a".repeat(64).parse().unwrap());
        assert!(p.gateway_ok(&h));
        assert!(!p.recovery_ok(&h));
        h.insert("x-multi-backup-recovery-authorization","b".repeat(64).parse().unwrap());
        assert!(p.recovery_ok(&h));
    }
    #[test]
    fn independently_provisioned_installations_reject_each_others_credentials(){
        use rand::RngCore;
        fn token()->Arc<Zeroizing<Vec<u8>>>{
            let mut raw=Zeroizing::new([0u8;32]);
            rand::rngs::OsRng.fill_bytes(&mut *raw);
            Arc::new(Zeroizing::new(hex::encode(&*raw).into_bytes()))
        }
        let first=SecurityPolicy{hardened:true,gate:Some(token()),recovery:Some(token()),
            readers:HashSet::from(["oidc:instance-a-reader".into()])};
        let second=SecurityPolicy{hardened:true,gate:Some(token()),recovery:Some(token()),
            readers:HashSet::from(["oidc:instance-b-reader".into()])};
        for (own,other) in [(&first,&second),(&second,&first)]{
            let mut headers=HeaderMap::new();
            headers.insert("x-multi-backup-private-gate",
                axum::http::HeaderValue::from_bytes(own.gate.as_ref().unwrap().as_slice()).unwrap());
            headers.insert("x-multi-backup-recovery-authorization",
                axum::http::HeaderValue::from_bytes(own.recovery.as_ref().unwrap().as_slice()).unwrap());
            assert!(own.gateway_ok(&headers)&&own.recovery_ok(&headers));
            assert!(!other.gateway_ok(&headers)&&!other.recovery_ok(&headers));
        }
        assert!(!second.can_browse("oidc:instance-a-reader","admin-b"));
        assert!(!first.can_browse("oidc:instance-b-reader","admin-a"));
        assert!(!second.can_restore("admin-a","admin-b"));
        assert!(!first.can_restore("admin-b","admin-a"));
    }
    #[test]
    fn user_privileges_are_deny_by_default() {
        let p=policy(true);
        assert!(p.can_restore("admin","admin"));
        assert!(!p.can_restore("oidc:reader-123","admin"));
        assert!(p.can_browse("oidc:reader-123","admin"));
        assert!(!p.can_browse("ldap:unexpected","admin"));
    }
}
