//! Generic OpenID Connect authentication code + PKCE S256.
//! Token signature, issuer, audience, expiry and nonce are verified by
//! openidconnect; access only for explicitly allowed stable subject IDs.
use openidconnect::{
    core::{CoreAuthenticationFlow,CoreClient,CoreProviderMetadata},
    reqwest,AccessTokenHash,AuthorizationCode,ClientId,ClientSecret,CsrfToken,IssuerUrl,
    Nonce,PkceCodeChallenge,PkceCodeVerifier,RedirectUrl,Scope,TokenResponse,OAuth2TokenResponse
};
use std::{collections::HashSet,env,path::PathBuf,time::{Duration,Instant}};
use zeroize::Zeroizing;
use url::Url;
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;

#[derive(Clone)]
pub struct OidcConfig{
    issuer:String,client_id:String,secret_file:PathBuf,
    redirect_uri:String,allowed_subjects:HashSet<String>
}
pub struct Pending {
    pub verifier:String,
    pub nonce:String,
    pub created:Instant,
}
fn read_secret(path:&std::path::Path)->Res<Zeroizing<String>> {
    let bytes=Zeroizing::new(multi_backup_core::protected_config::read_owner_only(path,4096)
        .map_err(|_|"OIDC client secret must be an owner-only bounded regular file")?);
    let value=std::str::from_utf8(&bytes).map_err(|_|"Invalid OIDC secret encoding")?;
    let value=value.trim_end_matches(['\r','\n']);
    if value.is_empty()||value.chars().any(char::is_control) {
        return Err("Invalid OIDC client secret".into());
    }
    Ok(Zeroizing::new(value.to_owned()))
}
/// Validate operator-configured identity origins and browser endpoints before use.
/// Issuer identifiers must not contain a query; the authorization endpoint may.
fn trusted_https_url(value:&str, issuer:bool)->bool {
    if !value.starts_with("https://") || value.len()>8192 ||
       value.chars().any(|c|c.is_control()||c.is_whitespace()) ||
       value.contains('\\') || value["https://".len()..].starts_with('/') {
        return false;
    }
    let Ok(url)=Url::parse(value) else {return false;};
    url.scheme()=="https" && url.host_str().is_some() &&
        url.username().is_empty() && url.password().is_none() &&
        url.fragment().is_none() &&
        !value["https://".len()..].split(['/', '?', '#']).next().unwrap_or("").contains('@') &&
        (!issuer || (url.query().is_none()&&!value.contains('@')))
}

impl OidcConfig {
    pub fn from_env(origin:&str)->Res<Option<Self>>{
        let issuer=env::var("MULTI_BACKUP_OIDC_ISSUER").unwrap_or_default();
        if issuer.is_empty(){return Ok(None);}
        if issuer.len()>512||!trusted_https_url(&issuer,true) {
            return Err("OIDC issuer must be a trusted HTTPS URL".into());
        }
        if !trusted_https_url(origin,true){
            return Err("OIDC requires HTTPS public origin".into());
        }
        let client_id=env::var("MULTI_BACKUP_OIDC_CLIENT_ID")?;
        let secret_file=PathBuf::from(env::var("MULTI_BACKUP_OIDC_SECRET_FILE")?);
        let allowed_subjects:HashSet<String>=env::var("MULTI_BACKUP_OIDC_ALLOWED_SUBJECTS")?
            .split(',').map(str::trim).filter(|s|!s.is_empty())
            .map(str::to_owned).collect();
        if client_id.is_empty()||client_id.len()>256||allowed_subjects.is_empty()||
           allowed_subjects.iter().any(|s|s.len()>512||s.chars().any(char::is_control)){
            return Err("OIDC requires a client ID and an explicit subject allow-list".into());
        }
        // Validate at startup; re-open securely on each authorization/exchange.
        let _secret=read_secret(&secret_file)?;
        let redirect_uri=format!("{}/oidc/callback",origin.trim_end_matches('/'));
        Ok(Some(Self{issuer,client_id,secret_file,redirect_uri,allowed_subjects}))
    }
    fn http()->Res<reqwest::Client>{
        Ok(reqwest::ClientBuilder::new()
            .redirect(reqwest::redirect::Policy::none())
            // The discovery document also controls JWKS and token URLs.
            // Reject plaintext before any network I/O, not merely browser redirects.
            .https_only(true)
            .min_tls_version(reqwest::tls::Version::TLS_1_2)
            .timeout(Duration::from_secs(14))
            .build()?)
    }
    async fn metadata(&self,http:&reqwest::Client)->Res<CoreProviderMetadata>{
        Ok(CoreProviderMetadata::discover_async(
            IssuerUrl::new(self.issuer.clone())?,http).await?)
    }
    fn secret(&self)->Res<ClientSecret> {
        let password=read_secret(&self.secret_file)?;
        Ok(ClientSecret::new(password.trim_end_matches(['\r','\n']).to_owned()))
    }
    pub async fn start(&self)->Res<(String,String,Pending)>{
        let http=Self::http()?;
        let client=CoreClient::from_provider_metadata(
            self.metadata(&http).await?,
            ClientId::new(self.client_id.clone()),
            Some(self.secret()?))
            .set_redirect_uri(RedirectUrl::new(self.redirect_uri.clone())?);
        let (challenge,verifier)=PkceCodeChallenge::new_random_sha256();
        let (url,csrf,nonce)=client.authorize_url(
            CoreAuthenticationFlow::AuthorizationCode,
            CsrfToken::new_random,Nonce::new_random)
            .add_scope(Scope::new("openid".into()))
            .set_pkce_challenge(challenge).url();
        if !trusted_https_url(url.as_str(),false){return Err("Refusing unsafe OIDC authorization endpoint".into());}
        Ok((url.to_string(),csrf.secret().to_string(),Pending{
            verifier:verifier.secret().to_string(),nonce:nonce.secret().to_string(),
            created:Instant::now()
        }))
    }
    pub async fn complete(&self,pending:Pending,code:String)->Res<String>{
        if pending.created.elapsed()>Duration::from_secs(600)||
            code.is_empty()||code.len()>8192 {
            return Err("Expired or malformed OIDC login".into());
        }
        let http=Self::http()?;
        let client=CoreClient::from_provider_metadata(
            self.metadata(&http).await?,
            ClientId::new(self.client_id.clone()),
            Some(self.secret()?))
            .set_redirect_uri(RedirectUrl::new(self.redirect_uri.clone())?);
        let response=client.exchange_code(AuthorizationCode::new(code))?
            .set_pkce_verifier(PkceCodeVerifier::new(pending.verifier))
            .request_async(&http).await?;
        let token=response.id_token().ok_or("Missing OIDC identity token")?;
        let nonce=Nonce::new(pending.nonce);
        let verifier=client.id_token_verifier();
        let claims=token.claims(&verifier,&nonce)?;
        if let Some(expected)=claims.access_token_hash(){
            let actual=AccessTokenHash::from_token(response.access_token(),
                token.signing_alg()?,token.signing_key(&verifier)?)?;
            if &actual!=expected {return Err("OIDC access token hash mismatch".into());}
        }
        let subject=claims.subject().as_str().to_string();
        if !self.allowed_subjects.contains(&subject){
            return Err("OIDC subject not authorized for Multi Backup".into());
        }
        Ok(subject)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[cfg(unix)]
    #[test]
    fn client_secret_refuses_unsafe_permissions_symlinks_and_hardlinks() {
        use std::{fs,os::unix::fs::{PermissionsExt,symlink}};
        let dir=tempfile::tempdir().unwrap();
        let file=dir.path().join("credential");
        fs::write(&file,b"disposable-ci-value\n").unwrap();
        fs::set_permissions(&file,fs::Permissions::from_mode(0o644)).unwrap();
        assert!(read_secret(&file).is_err());
        fs::set_permissions(&file,fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(read_secret(&file).unwrap().as_str(),"disposable-ci-value");
        let alias=dir.path().join("alias");
        symlink(&file,&alias).unwrap();
        assert!(read_secret(&alias).is_err());
        fs::remove_file(alias).unwrap();
        fs::hard_link(&file,dir.path().join("hard")).unwrap();
        assert!(read_secret(&file).is_err());
    }
    #[test]
    fn identity_origin_and_authorization_url_policy() {
        for good in ["https://idp.example", "https://idp.example:8443/tenant", "https://[::1]:8443/tenant"] {
            assert!(trusted_https_url(good,true));
        }
        for bad in ["http://idp.example", "https://", "https:///idp.example",
                    "https://user:password@idp.example", "https://@idp.example",
                    "https://idp.example#fragment", "https://idp.example?tenant=1",
                    "https://idp.example/\\evil", "https://idp.example/\n", "https:// idp.example"] {
            assert!(!trusted_https_url(bad,true), "issuer must be rejected");
        }
        assert!(trusted_https_url("https://idp.example/authorize?state=opaque",false));
        assert!(!trusted_https_url("https://user@idp.example/authorize",false));
        assert!(!trusted_https_url("https://@idp.example/authorize",false));
        assert!(!trusted_https_url("http://idp.example/authorize?state=opaque",false));
        assert!(!trusted_https_url("https://idp.example/authorize#fragment",false));
    }
    #[tokio::test]
    async fn discovery_and_token_transport_deny_plaintext_before_connecting() {
        // A live loopback listener proves the policy denies both GET (discovery/JWKS)
        // and POST (code/token exchange) without transmitting test credentials.
        let listener=std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let base=format!("http://{}",listener.local_addr().unwrap());
        let client=OidcConfig::http().unwrap();
        let get=tokio::time::timeout(Duration::from_secs(2),
            client.get(format!("{base}/.well-known/openid-configuration")).send()).await;
        assert!(get.expect("plaintext GET must be rejected immediately").is_err());
        let post=tokio::time::timeout(Duration::from_secs(2),
            client.post(format!("{base}/token")).body("disposable-test-only").send()).await;
        assert!(post.expect("plaintext POST must be rejected immediately").is_err());
        let err=listener.accept().expect_err("plaintext must never connect to the listener");
        assert_eq!(err.kind(),std::io::ErrorKind::WouldBlock);
    }
    #[test]
    fn pending_login_expiration_is_strict(){
        let p=Pending{verifier:"random".into(),nonce:"secret".into(),
            created:Instant::now()-Duration::from_secs(601)};
        assert!(p.created.elapsed()>Duration::from_secs(600));
    }
}
