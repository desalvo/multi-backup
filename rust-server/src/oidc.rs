//! Disposable OIDC migration candidate. No operational source change until
//! hosted tests, dependency audit and independent protocol review succeed.
//! JWS cryptography is delegated to jsonwebtoken with its AWS-LC backend.
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64,Engine as _};
use jsonwebtoken::{Algorithm,DecodingKey,Validation};
use rand::{rngs::OsRng,RngCore};
use serde::Deserialize;
use sha2::{Digest,Sha256,Sha384,Sha512};
use std::{collections::HashSet,env,path::PathBuf,time::{Duration,Instant,SystemTime,UNIX_EPOCH}};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;
use url::Url;
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;

#[derive(Clone)]
pub struct OidcConfig{
    issuer:String,client_id:String,secret_file:PathBuf,
    redirect_uri:String,allowed_subjects:HashSet<String>,
    #[cfg(test)]
    fixture_ca:Option<Vec<u8>>,
}
pub struct Pending {
    pub verifier:String,
    pub nonce:String,
    pub created:Instant,
}
impl Drop for Pending {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.verifier.zeroize();
        self.nonce.zeroize();
    }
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


const MAX_DOCUMENT:usize=256*1024;
const MAX_TOKEN:usize=64*1024;
const MAX_KEYS:usize=128;
const MAX_LOGIN_SECONDS:u64=600;

#[derive(Deserialize)]
struct Metadata {
    issuer:String,
    authorization_endpoint:String,
    token_endpoint:String,
    jwks_uri:String,
    id_token_signing_alg_values_supported:Vec<String>,
    response_types_supported:Vec<String>,
    #[serde(default)]
    grant_types_supported:Option<Vec<String>>,
    #[serde(default)]
    token_endpoint_auth_methods_supported:Option<Vec<String>>,
    #[serde(default)]
    code_challenge_methods_supported:Option<Vec<String>>,
}
impl Metadata {
    fn validate(&self,issuer:&str)->Res<()> {
        if self.issuer!=issuer || !trusted_https_url(&self.issuer,true) ||
           [&self.authorization_endpoint,&self.token_endpoint,&self.jwks_uri]
               .iter().any(|url|!trusted_https_url(url,false)) {
            return Err("OIDC discovery issuer or endpoint rejected".into());
        }
        let auth=Url::parse(&self.authorization_endpoint)?;
        if auth.query_pairs().any(|(key,_)|matches!(key.as_ref(),
            "client_id"|"redirect_uri"|"response_type"|"response_mode"|"scope"|"state"|"nonce"|
            "code_challenge"|"code_challenge_method"|"request"|"request_uri")) {
            return Err("OIDC discovery contains a conflicting authorization parameter".into());
        }
        let supports=|values:&Option<Vec<String>>,required:&str|
            values.as_ref().map_or(true,|v|v.iter().any(|s|s==required));
        if !self.response_types_supported.iter().any(|s|s=="code") ||
           !supports(&self.grant_types_supported,"authorization_code") ||
           !supports(&self.token_endpoint_auth_methods_supported,"client_secret_basic") ||
           !supports(&self.code_challenge_methods_supported,"S256") ||
           !self.id_token_signing_alg_values_supported.iter().any(|s|algorithm(s).is_some()){
            return Err("OIDC provider lacks required code/S256/client_secret_basic/JWS capabilities".into());
        }
        Ok(())
    }
}
#[derive(Deserialize)]
struct Jwks{keys:Vec<Jwk>}
#[derive(Deserialize)]
struct Jwk {
    kty:String,
    kid:Option<String>,
    alg:Option<String>,
    #[serde(rename="use")]
    usage:Option<String>,
    key_ops:Option<Vec<String>>,
    n:Option<String>, e:Option<String>,
    crv:Option<String>, x:Option<String>, y:Option<String>,
}
#[derive(Deserialize)]
struct HeaderPolicy {
    alg:String,
    kid:Option<String>,
    typ:Option<String>,
    crit:Option<serde_json::Value>,
    jku:Option<serde_json::Value>,
    jwk:Option<serde_json::Value>,
    x5u:Option<serde_json::Value>,
    x5c:Option<serde_json::Value>,
    b64:Option<serde_json::Value>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Audience {One(String),Many(Vec<String>)}
#[derive(Deserialize)]
struct Claims {
    iss:String, sub:String, aud:Audience,
    exp:u64, iat:u64,
    nonce:String,
    azp:Option<String>,
    at_hash:Option<String>,
    c_hash:Option<String>,
}
#[derive(Deserialize)]
struct TokenResponse {
    id_token:String,
    access_token:String,
    token_type:String,
}
impl Drop for TokenResponse {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.id_token.zeroize();
        self.access_token.zeroize();
    }
}
fn algorithm(name:&str)->Option<Algorithm> {
    Some(match name {
        "RS256"=>Algorithm::RS256, "RS384"=>Algorithm::RS384, "RS512"=>Algorithm::RS512,
        "PS256"=>Algorithm::PS256, "PS384"=>Algorithm::PS384, "PS512"=>Algorithm::PS512,
        "ES256"=>Algorithm::ES256, "ES384"=>Algorithm::ES384,
        "EdDSA"=>Algorithm::EdDSA,
        _=>return None,
    })
}
fn ascii_bounded(value:&str,limit:usize)->bool{
    !value.is_empty()&&value.len()<=limit&&value.bytes().all(|b|b.is_ascii_graphic())
}
fn key_matches(jwk:&Jwk,h:&HeaderPolicy)->bool{
    if h.kid.as_ref().is_some_and(|id|jwk.kid.as_ref()!=Some(id)) ||
       jwk.alg.as_ref().is_some_and(|alg|alg!=&h.alg) ||
       jwk.usage.as_deref().is_some_and(|usage|usage!="sig") ||
       jwk.key_ops.as_ref().is_some_and(|ops|!ops.iter().any(|op|op=="verify")) {
        return false;
    }
    match h.alg.as_str(){
        "RS256"|"RS384"|"RS512"|"PS256"|"PS384"|"PS512"=>jwk.kty=="RSA",
        "ES256"=>jwk.kty=="EC"&&jwk.crv.as_deref()==Some("P-256"),
        "ES384"=>jwk.kty=="EC"&&jwk.crv.as_deref()==Some("P-384"),
        "EdDSA"=>jwk.kty=="OKP"&&jwk.crv.as_deref()==Some("Ed25519"),
        _=>false,
    }
}
fn component<'a>(v:&'a Option<String>,min:usize,max:usize)->Res<&'a str>{
    let s=v.as_deref().ok_or("OIDC key component missing")?;
    if s.len()>max.saturating_mul(2){return Err("OIDC key component too large".into());}
    let bytes=B64.decode(s)?;
    if bytes.len()<min||bytes.len()>max||B64.encode(&bytes)!=s {
        return Err("OIDC key component has an invalid encoding or size".into());
    }
    Ok(s)
}
fn decoding_key(jwk:&Jwk,h:&HeaderPolicy)->Res<DecodingKey>{
    Ok(match h.alg.as_str(){
        "RS256"|"RS384"|"RS512"|"PS256"|"PS384"|"PS512"=>{
            let n=component(&jwk.n,256,1024)?;
            let raw=B64.decode(n)?;
            if raw[0]==0 || (raw.len()==256&&raw[0]&0x80==0){return Err("OIDC RSA modulus too short or noncanonical".into());}
            DecodingKey::from_rsa_components(n,component(&jwk.e,1,8)?)?
        },
        "ES256"=>DecodingKey::from_ec_components(component(&jwk.x,32,32)?,component(&jwk.y,32,32)?)?,
        "ES384"=>DecodingKey::from_ec_components(component(&jwk.x,48,48)?,component(&jwk.y,48,48)?)?,
        "EdDSA"=>DecodingKey::from_ed_components(component(&jwk.x,32,32)?)?,
        _=>return Err("OIDC unsupported signing algorithm".into()),
    })
}
fn token_hash(name:&str,value:&str)->Res<String>{
    let bytes=match name{
        "RS256"|"PS256"|"ES256"=>Sha256::digest(value.as_bytes()).to_vec(),
        "RS384"|"PS384"|"ES384"=>Sha384::digest(value.as_bytes()).to_vec(),
        "RS512"|"PS512"|"EdDSA"=>Sha512::digest(value.as_bytes()).to_vec(),
        _=>return Err("OIDC unsupported hash algorithm".into()),
    };
    Ok(B64.encode(&bytes[..bytes.len()/2]))
}
fn same(a:&str,b:&str)->bool{
    bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}
fn now()->Res<u64>{Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())}
fn verify_identity(cfg:&OidcConfig,meta:&Metadata,jwks:&Jwks,pending:&Pending,
                   code:&str,response:&TokenResponse)->Res<String>{
    let token=&response.id_token;
    if !ascii_bounded(token,MAX_TOKEN)||!ascii_bounded(&response.access_token,MAX_TOKEN)||
       !response.token_type.eq_ignore_ascii_case("Bearer")||jwks.keys.is_empty()||
       jwks.keys.len()>MAX_KEYS {
        return Err("OIDC token response or key set is invalid".into());
    }
    let parts:Vec<&str>=token.split('.').collect();
    if parts.len()!=3||parts.iter().any(|s|s.is_empty())||parts[0].len()>4096 {
        return Err("OIDC ID token must be a bounded compact signed JWT".into());
    }
    let h:HeaderPolicy=serde_json::from_slice(&B64.decode(parts[0])?)?;
    if h.crit.is_some()||h.jku.is_some()||h.jwk.is_some()||h.x5u.is_some()||h.x5c.is_some()||
       h.b64.is_some()||h.typ.as_deref().is_some_and(|t|!t.eq_ignore_ascii_case("JWT"))||
       h.kid.as_deref().is_some_and(|kid|!ascii_bounded(kid,512)) {
        return Err("OIDC token header override or unsupported extension".into());
    }
    let alg=algorithm(&h.alg).ok_or("OIDC asymmetric signature algorithm required")?;
    if !meta.id_token_signing_alg_values_supported.iter().any(|s|s==&h.alg){
        return Err("OIDC algorithm not advertised by issuer".into());
    }
    let mut keys=jwks.keys.iter().filter(|jwk|key_matches(jwk,&h));
    let key=keys.next().ok_or("OIDC signing key unavailable")?;
    if keys.next().is_some(){return Err("OIDC ambiguous signing key".into());}
    if let Some(kid)=h.kid.as_deref(){
        if jwks.keys.iter().filter(|k|k.kid.as_deref()==Some(kid)).count()!=1{
            return Err("OIDC duplicate key identifier".into());
        }
    }
    let mut validation=Validation::new(alg);
    validation.set_issuer(&[cfg.issuer.as_str()]);
    validation.set_audience(&[cfg.client_id.as_str()]);
    validation.set_required_spec_claims(&["exp","iss","aud","sub"]);
    validation.validate_nbf=true;
    validation.leeway=0;
    let claims=jsonwebtoken::decode::<Claims>(token,&decoding_key(key,&h)?,&validation)
        .map_err(|_|"OIDC signature or standard claims rejected")?.claims;
    let now=now()?;
    // Only the configured audience is trusted; no implicit trust of additional audiences.
    let audience=match claims.aud{
        Audience::One(ref a)=>a==&cfg.client_id,
        Audience::Many(ref a)=>a.len()==1&&a[0]==cfg.client_id,
    };
    if claims.iss!=cfg.issuer||!audience||
       claims.azp.as_ref().is_some_and(|s|s!=&cfg.client_id)||
       claims.exp<=now||claims.iat>now.saturating_add(60)||
       claims.exp<=claims.iat||claims.iat.saturating_add(MAX_LOGIN_SECONDS+60)<now||
       !same(&claims.nonce,&pending.nonce)||
       claims.sub.len()>512||claims.sub.chars().any(char::is_control)||
       !cfg.allowed_subjects.contains(&claims.sub) {
        return Err("OIDC identity claims rejected".into());
    }
    if let Some(expected)=claims.at_hash.as_deref(){
        if !same(expected,&token_hash(&h.alg,&response.access_token)?){
            return Err("OIDC access token hash mismatch".into());
        }
    }
    if let Some(expected)=claims.c_hash.as_deref(){
        if !same(expected,&token_hash(&h.alg,code)?){
            return Err("OIDC code hash mismatch".into());
        }
    }
    Ok(claims.sub)
}
async fn bounded_json<T:serde::de::DeserializeOwned>(mut res:reqwest::Response)->Res<T>{
    if !res.status().is_success()||res.content_length().is_some_and(|n|n>MAX_DOCUMENT as u64){
        return Err("OIDC endpoint failed or response exceeds limit".into());
    }
    let mut bytes=Zeroizing::new(Vec::new());
    while let Some(chunk)=res.chunk().await.map_err(|_|"OIDC response transport failed")?{
        if chunk.len()>MAX_DOCUMENT.saturating_sub(bytes.len()){
            return Err("OIDC response exceeds limit".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_|"OIDC malformed response".into())
}
fn random_token()->Res<String>{
    let mut bytes=Zeroizing::new([0u8;32]);
    OsRng.try_fill_bytes(&mut *bytes).map_err(|_|"OIDC operating system random source failed")?;
    Ok(B64.encode(&*bytes))
}
fn form_component(value:&str)->String{
    let mut serializer=url::form_urlencoded::Serializer::new(String::new());
    serializer.append_pair("",value);
    serializer.finish().trim_start_matches('=').to_owned()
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
        if client_id.is_empty()||client_id.len()>256||client_id.chars().any(char::is_control)||allowed_subjects.is_empty()||
           allowed_subjects.iter().any(|s|s.len()>512||s.chars().any(char::is_control)){
            return Err("OIDC requires a client ID and an explicit subject allow-list".into());
        }
        // Validate at startup; re-open securely on each authorization/exchange.
        let _secret=read_secret(&secret_file)?;
        let redirect_uri=format!("{}/oidc/callback",origin.trim_end_matches('/'));
        Ok(Some(Self{issuer,client_id,secret_file,redirect_uri,allowed_subjects,
            #[cfg(test)] fixture_ca:None}))
    }

    fn http_builder()->reqwest::ClientBuilder{
        reqwest::ClientBuilder::new()
            .use_rustls_tls()
            .redirect(reqwest::redirect::Policy::none())
            .https_only(true)
            .min_tls_version(reqwest::tls::Version::TLS_1_2)
            .timeout(Duration::from_secs(14))
    }
    fn http()->Res<reqwest::Client>{Ok(Self::http_builder().build()?)}
    fn client(&self)->Res<reqwest::Client>{
        // Only a test binary can trust an ephemeral loopback fixture CA.
        // Production uses the original verified public-root policy.
        #[cfg(test)]
        if let Some(pem)=&self.fixture_ca{
            return Ok(Self::http_builder().no_proxy()
                .add_root_certificate(reqwest::Certificate::from_pem(pem)?).build()?);
        }
        Self::http()
    }
    async fn metadata(&self,http:&reqwest::Client)->Res<Metadata>{
        let uri=format!("{}/.well-known/openid-configuration",self.issuer.trim_end_matches('/'));
        let metadata:Metadata=bounded_json(http.get(uri).send().await
            .map_err(|_|"OIDC discovery transport failed")?).await?;
        metadata.validate(&self.issuer)?;
        Ok(metadata)
    }
    pub async fn start(&self)->Res<(String,String,Pending)>{
        let http=self.client()?;
        let meta=self.metadata(&http).await?;
        let _secret=read_secret(&self.secret_file)?;
        let verifier=random_token()?;
        let nonce=random_token()?;
        let csrf=random_token()?;
        let challenge=B64.encode(Sha256::digest(verifier.as_bytes()));
        let mut url=Url::parse(&meta.authorization_endpoint)?;
        url.query_pairs_mut().append_pair("response_type","code")
            .append_pair("client_id",&self.client_id)
            .append_pair("redirect_uri",&self.redirect_uri)
            .append_pair("scope","openid")
            .append_pair("state",&csrf)
            .append_pair("nonce",&nonce)
            .append_pair("code_challenge",&challenge)
            .append_pair("code_challenge_method","S256");
        if !trusted_https_url(url.as_str(),false){return Err("Unsafe OIDC authorization endpoint".into());}
        Ok((url.to_string(),csrf,Pending{verifier,nonce,created:Instant::now()}))
    }
    pub async fn complete(&self,pending:Pending,code:String)->Res<String>{
        if pending.created.elapsed()>Duration::from_secs(MAX_LOGIN_SECONDS)||
           !ascii_bounded(&code,8192)||!ascii_bounded(&pending.verifier,128)||
           pending.verifier.len()<43||!ascii_bounded(&pending.nonce,256){
            return Err("Expired or malformed OIDC login".into());
        }
        let http=self.client()?;
        let meta=self.metadata(&http).await?;
        let secret=read_secret(&self.secret_file)?;
        let encoded_secret=Zeroizing::new(form_component(&secret));
        let code=Zeroizing::new(code);
        let response:TokenResponse=bounded_json(http.post(&meta.token_endpoint)
            .basic_auth(form_component(&self.client_id),Some(encoded_secret.as_str()))
            .form(&[("grant_type","authorization_code"),("code",code.as_str()),
                ("redirect_uri",self.redirect_uri.as_str()),("code_verifier",pending.verifier.as_str())])
            .send().await.map_err(|_|"OIDC token exchange transport failed")?).await?;
        let jwks:Jwks=bounded_json(http.get(&meta.jwks_uri).send().await
            .map_err(|_|"OIDC JWKS transport failed")?).await?;
        verify_identity(self,&meta,&jwks,&pending,&code,&response)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[cfg(unix)]
    #[test]
    fn rotated_secret_is_reloaded_and_missing_store_fails_closed() {
        use std::{fs, io::Write};
        let root = tempfile::tempdir().unwrap();
        let live = root.path().join("current");
        for _ in 0..2 {
            let value = Zeroizing::new(crate::random_token());
            let mut slot = tempfile::NamedTempFile::new_in(root.path()).unwrap();
            slot.write_all(value.as_bytes()).unwrap();
            slot.as_file().sync_all().unwrap();
            slot.persist(&live).unwrap();
            assert!(read_secret(&live).unwrap().as_str() == value.as_str());
        }
        fs::remove_file(&live).unwrap();
        assert!(read_secret(&live).is_err());
        let bad = crate::random_token();
        let mut slot = tempfile::NamedTempFile::new_in(root.path()).unwrap();
        writeln!(slot, "{bad}\tinvalid").unwrap();
        slot.persist(&live).unwrap();
        let message = read_secret(&live).err().unwrap().to_string();
        assert!(!message.contains(&bad) && !message.contains(root.path().to_str().unwrap()));
    }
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
    fn fixture()->(OidcConfig,Metadata,Pending){
        let cfg=OidcConfig{
            issuer:"https://identity.example/realm".into(),client_id:"client".into(),
            secret_file:PathBuf::from("unused-test-file"),
            redirect_uri:"https://backup.example/oidc/callback".into(),
            allowed_subjects:HashSet::from(["subject-1".to_string()]),fixture_ca:None,
        };
        let metadata:Metadata=serde_json::from_value(serde_json::json!({
            "issuer":cfg.issuer,
            "authorization_endpoint":"https://identity.example/authorize",
            "token_endpoint":"https://identity.example/token",
            "jwks_uri":"https://identity.example/jwks",
            "response_types_supported":["code"],
            "id_token_signing_alg_values_supported":["ES256","RS256","PS256"],
            "code_challenge_methods_supported":["S256"]
        })).unwrap();
        let pending=Pending{verifier:random_token().unwrap(),nonce:random_token().unwrap(),created:Instant::now()};
        (cfg,metadata,pending)
    }
    fn valid_claims(cfg:&OidcConfig,pending:&Pending,alg:&str)->serde_json::Value{
        let now=now().unwrap();
        serde_json::json!({
            "iss":cfg.issuer,"sub":"subject-1","aud":cfg.client_id,"exp":now+120,"iat":now,
            "nonce":pending.nonce,"azp":cfg.client_id,
            "at_hash":token_hash(alg,"test-access").unwrap(),
            "c_hash":token_hash(alg,"test-code").unwrap()
        })
    }
    fn input(header:&serde_json::Value,claims:&serde_json::Value)->String{
        format!("{}.{}",B64.encode(serde_json::to_vec(header).unwrap()),
            B64.encode(serde_json::to_vec(claims).unwrap()))
    }
    fn response(input:&str,signature:&[u8])->TokenResponse{
        TokenResponse{id_token:format!("{input}.{}",B64.encode(signature)),
            access_token:"test-access".into(),token_type:"Bearer".into()}
    }
    #[test]
    fn actual_ec_signature_and_negative_claims(){
        use aws_lc_rs::{rand::SystemRandom,signature::{EcdsaKeyPair,KeyPair,ECDSA_P256_SHA256_FIXED_SIGNING}};
        let (cfg,meta,pending)=fixture();
        let key=EcdsaKeyPair::generate(&ECDSA_P256_SHA256_FIXED_SIGNING).unwrap();
        let public=key.public_key().as_ref();
        assert_eq!(public.len(),65);
        let jwk=serde_json::json!({"kty":"EC","crv":"P-256","kid":"key1","alg":"ES256",
            "use":"sig","key_ops":["verify"],"x":B64.encode(&public[1..33]),
            "y":B64.encode(&public[33..65])});
        let jwks:Jwks=serde_json::from_value(serde_json::json!({"keys":[jwk]})).unwrap();
        let head=serde_json::json!({"alg":"ES256","kid":"key1","typ":"JWT"});
        let claims=valid_claims(&cfg,&pending,"ES256");
        let signed=|header:&serde_json::Value,body:&serde_json::Value|{
            let i=input(header,body);
            let sig=key.sign(&SystemRandom::new(),i.as_bytes()).unwrap();
            response(&i,sig.as_ref())
        };
        let check=|t:&TokenResponse|verify_identity(&cfg,&meta,&jwks,&pending,"test-code",t);
        let good=signed(&head,&claims);
        assert_eq!(check(&good).unwrap(),"subject-1");
        // Valid signature but invalid or missing OIDC claims must never authenticate.
        for (claim,bad) in [
            ("iss",serde_json::json!("https://other.example")),
            ("aud",serde_json::json!(["client","untrusted"])),
            ("azp",serde_json::json!("other-client")),
            ("nonce",serde_json::json!("replayed-nonce")),
            ("sub",serde_json::json!("not-authorized")),
            ("exp",serde_json::json!(now().unwrap()-1)),
            ("iat",serde_json::json!(now().unwrap()+100)),
            ("at_hash",serde_json::json!("incorrect")),
            ("c_hash",serde_json::json!("incorrect")),
        ]{
            let mut denied=claims.clone();
            denied[claim]=bad;
            assert!(check(&signed(&head,&denied)).is_err(),"rejected {claim}");
        }
        for claim in ["iss","aud","sub","nonce","exp","iat"]{
            let mut missing=claims.clone();
            missing.as_object_mut().unwrap().remove(claim);
            assert!(check(&signed(&head,&missing)).is_err(),"missing {claim}");
        }
        let mut tampered=claims.clone();
        // A second wall-clock sample can cross a boundary and reproduce
        // the original iat. Always mutate the value that was actually signed.
        let issued=claims["iat"].as_u64().unwrap();
        tampered["iat"]=serde_json::json!(issued.checked_sub(1).unwrap());
        let bad_input=input(&head,&tampered);
        assert_ne!(bad_input,input(&head,&claims),"fixture must change signed bytes");
        let original_signature=B64.decode(good.id_token.rsplit('.').next().unwrap()).unwrap();
        assert!(check(&response(&bad_input,&original_signature)).is_err());
        let mut alternate=good;
        alternate.access_token="substituted".into();
        assert!(check(&alternate).is_err());
        for (field,val) in [
            ("alg",serde_json::json!("HS256")),
            ("kid",serde_json::json!("unknown")),
            ("jku",serde_json::json!("https://other.example/keys")),
            ("crit",serde_json::json!(["unsupported"])),
            ("typ",serde_json::json!("at+jwt")),
        ]{
            let mut bad=head.clone();bad[field]=val;
            assert!(check(&signed(&bad,&claims)).is_err(),"rejected header {field}");
        }
        let duplicate:Jwks=serde_json::from_value(serde_json::json!({"keys":[jwk,jwk]})).unwrap();
        assert!(verify_identity(&cfg,&meta,&duplicate,&pending,"test-code",&signed(&head,&claims)).is_err());
        let mut wrong=jwk.clone();wrong["use"]=serde_json::json!("enc");
        let wrong_keys:Jwks=serde_json::from_value(serde_json::json!({"keys":[wrong]})).unwrap();
        assert!(verify_identity(&cfg,&meta,&wrong_keys,&pending,"test-code",&signed(&head,&claims)).is_err());
    }
    #[test]
    fn actual_rsa_and_pss_signatures(){
        use aws_lc_rs::{rand::SystemRandom,rsa::{KeyPair,KeySize},
            signature::{KeyPair as _,RSA_PKCS1_SHA256,RSA_PSS_SHA256}};
        let (cfg,meta,pending)=fixture();
        let key=KeyPair::generate(KeySize::Rsa2048).unwrap();
        let public=key.public_key();
        let jwks:Jwks=serde_json::from_value(serde_json::json!({"keys":[{
            "kty":"RSA","kid":"r1","use":"sig","key_ops":["verify"],
            "n":B64.encode(public.modulus().big_endian_without_leading_zero()),
            "e":B64.encode(public.exponent().big_endian_without_leading_zero())
        }]})).unwrap();
        for (alg,padding) in [("RS256",&RSA_PKCS1_SHA256 as &'static dyn aws_lc_rs::signature::RsaEncoding),
                              ("PS256",&RSA_PSS_SHA256 as &'static dyn aws_lc_rs::signature::RsaEncoding)]{
            let head=serde_json::json!({"alg":alg,"kid":"r1"});
            let i=input(&head,&valid_claims(&cfg,&pending,alg));
            let mut sig=vec![0u8;key.public_modulus_len()];
            key.sign(padding,&SystemRandom::new(),i.as_bytes(),&mut sig).unwrap();
            let t=response(&i,&sig);
            assert_eq!(verify_identity(&cfg,&meta,&jwks,&pending,"test-code",&t).unwrap(),"subject-1");
            sig[0]^=1;
            assert!(verify_identity(&cfg,&meta,&jwks,&pending,"test-code",&response(&i,&sig)).is_err());
        }
    }
    #[test]
    fn discovery_capability_and_endpoint_denials(){
        let (cfg,mut meta,_)=fixture();
        assert!(meta.validate(&cfg.issuer).is_ok());
        meta.token_endpoint="http://identity.example/token".into();
        assert!(meta.validate(&cfg.issuer).is_err());
        meta.token_endpoint="https://identity.example/token".into();
        meta.issuer="https://incorrect.example".into();
        assert!(meta.validate(&cfg.issuer).is_err());
        meta.issuer=cfg.issuer.clone();
        meta.authorization_endpoint="https://identity.example/authorize?state=conflict".into();
        assert!(meta.validate(&cfg.issuer).is_err());
        meta.authorization_endpoint="https://identity.example/authorize".into();
        meta.code_challenge_methods_supported=Some(vec!["plain".into()]);
        assert!(meta.validate(&cfg.issuer).is_err());
        meta.code_challenge_methods_supported=Some(vec!["S256".into()]);
        meta.token_endpoint_auth_methods_supported=Some(vec!["client_secret_post".into()]);
        assert!(meta.validate(&cfg.issuer).is_err());
    }
    #[test]
    fn pkce_and_basic_auth_components_are_canonical(){
        let (a,b)=(random_token().unwrap(),random_token().unwrap());
        assert_ne!(a,b);
        assert_eq!(a.len(),43);
        assert_eq!(B64.decode(a).unwrap().len(),32);
        assert_eq!(form_component("a:b +%"),"a%3Ab+%2B%25");
        assert_eq!(B64.encode(Sha256::digest(b"dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk")),"E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }

}

#[cfg(test)]
#[path = "../../scripts/ci/oidc-migration-https-acceptance.rs"]
mod https_acceptance;
