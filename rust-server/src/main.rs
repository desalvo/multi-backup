//! Authenticated Rust web server for the compiled backup core.
//! Fail closed: local Argon2id login is operational; LDAP/OIDC MUST NOT be
//! advertised or enabled until implemented and externally verified.
mod smtp;
mod ldap;
mod oidc;
mod dav;
mod security;
mod cluster;
#[cfg(test)]
mod live_pg_acceptance;
mod agent_registry;
mod agent_api;
mod cluster_worker;
mod internal_db_backup;
mod signed_worm;
mod monitoring;
mod cloud_api;
mod dynamic_inventory;
mod release_status;
use security::SecurityPolicy;
use dav::DavConfig;
use smtp::SmtpConfig;
use ldap::LdapConfig;
use oidc::{OidcConfig,Pending};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::SaltString};
use axum::{extract::{Form, Json, State}, http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post}, Router};
use rand::RngCore;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::HashMap, fs, fs::OpenOptions, io::Write,
    net::SocketAddr, path::PathBuf, sync::{Arc, Mutex},
    time::{Duration, Instant}};
use zeroize::{Zeroize,Zeroizing};

#[derive(Clone)]
struct AppState(Arc<AppConfig>);
struct AppConfig {
    name: String,
    password_hash: String,
    origin: String,
    security: SecurityPolicy,
    cloud_config: Option<PathBuf>,
    cloud_write_enabled: bool,
    cloud_delete_enabled: bool,
    cloud_recovery_enabled: bool,
    root: PathBuf,
    expected_storage_id: Option<String>,
    identity: Option<PathBuf>,
    immutable_vault_root: Option<multi_backup_core::local_vault_broker::LocalVault>,
    s3_vault_config: Option<signed_worm::Provision>,
    exports: PathBuf,
    audit: PathBuf,
    smtp: Option<SmtpConfig>,
    dav: Option<DavConfig>,
    ldap: Option<LdapConfig>,
    oidc: Option<OidcConfig>,
    pending_oidc: Mutex<HashMap<String,Pending>>,
    sessions: Mutex<HashMap<String, Session>>,
    failed_logins: Mutex<HashMap<String, (Instant,u32)>>,
    last_smtp_test: Mutex<Option<Instant>>,
    cluster: Option<cluster::Database>,
    agent_proxy_key: Option<Zeroizing<String>>,
}
#[derive(Clone)]
struct Session { csrf: String, until: Instant, user: String }
#[derive(Deserialize)]
struct Login { username: String, password: String }
impl Drop for Login { fn drop(&mut self) { self.password.zeroize(); } }
#[derive(Deserialize)]
struct Export { backup_id: String, selection: Option<String>, selections: Option<Vec<String>> }
#[derive(Deserialize)]
struct VaultRestore { id: String }

fn random_token() -> String {
    let mut bytes=[0u8;32];rand::rngs::OsRng.fill_bytes(&mut bytes);hex::encode(bytes)
}
// The parent directory must be reserved to this service. Validate the opened
// object before any payload I/O, even when the name was replaced concurrently.
fn audit_file(path: &std::path::Path, append: bool) -> std::io::Result<fs::File> {
    use std::io::{Error, ErrorKind};
    let denied = || Error::new(ErrorKind::PermissionDenied, "Unsafe audit file");
    let mut options = OpenOptions::new();
    if append {
        if let Some(parent) = path.parent() { fs::create_dir_all(parent)?; }
        options.create(true).append(true);
    } else {
        options.read(true);
    }
    #[cfg(unix)] {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(windows)] {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x00200000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    let file = options.open(path)?;
    let fd = file.metadata()?;
    let named = fs::symlink_metadata(path).map_err(|_| denied())?;
    if !fd.is_file() || !named.is_file() { return Err(denied()); }
    #[cfg(unix)] {
        use std::os::unix::fs::MetadataExt;
        // SAFETY: geteuid has no arguments or preconditions.
        if fd.uid() != unsafe { libc::geteuid() } || fd.nlink() != 1 || fd.mode() & 0o077 != 0
            || fd.dev() != named.dev() || fd.ino() != named.ino() {
            return Err(denied());
        }
    }
    #[cfg(windows)] {
        use std::os::windows::fs::MetadataExt;
        if fd.file_attributes() & 0x400 != 0 || named.file_attributes() & 0x400 != 0 {
            return Err(denied());
        }
    }
    Ok(file)
}

fn audit_actor(state:&AppConfig,event:&str,actor:&str) {
    let line=json!({"time":multi_backup_core::utc_time::rfc3339_auto(multi_backup_core::utc_time::now()),
        "event":event,"user":actor});
    let result = audit_file(&state.audit, true).and_then(|mut log| {
        log.write_all(format!("{line}\n").as_bytes())?;
        log.sync_data()
    });
    if result.is_err() { eprintln!("Audit append unavailable. Check private storage permissions."); }
}
fn audit(state:&AppConfig,event:&str){audit_actor(state,event,"system");}
fn oidc_cookie_state(headers:&HeaderMap)->Option<String>{
    let cookie=headers.get(header::COOKIE)?.to_str().ok()?;
    let state=cookie.split(';').find_map(|item|
        item.trim().strip_prefix("mb_oidc_state="))?;
    if (16..=512).contains(&state.len()) &&
       state.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_'){
        Some(state.to_string())
    }else{None}
}

// Keep local administration and external authentication namespaces disjoint.
// Legacy LDAP sessions stored a bare name; require a fresh login rather than
// silently assigning a new principal to existing shared-session records.
fn valid_admin_name(name:&str)->bool{
    !name.is_empty() && name.len()<=128 && name.trim()==name &&
        !name.contains(':') && !name.chars().any(char::is_control)
}
fn login_principal(name:&str,local:bool)->String{
    if local{name.to_owned()}else{format!("ldap:{name}")}
}
fn valid_session_principal(user:&str,admin:&str)->bool{
    if user==admin{return valid_admin_name(admin);}
    if let Some(name)=user.strip_prefix("ldap:"){
        return (3..=80).contains(&name.len()) && name.bytes().all(|b|
            b.is_ascii_alphanumeric() || matches!(b,b'_'|b'-'|b'.'|b'@'));
    }
    user.strip_prefix("oidc:").is_some_and(|subject|
        !subject.is_empty() && subject.len()<=512 && !subject.chars().any(char::is_control))
}
const SESSION_LIMIT: usize = 100;

fn insert_local_session(sessions: &mut HashMap<String,Session>, token: &str, user: &str, csrf: String) -> bool {
    let now = Instant::now();
    sessions.retain(|_, entry| entry.until > now);
    if sessions.len() >= SESSION_LIMIT || sessions.contains_key(token) { return false; }
    sessions.insert(token.to_owned(), Session {
        csrf, until: now + Duration::from_secs(8*3600), user: user.to_owned()
    });
    true
}

async fn admit_session(state: &AppConfig, token: &str, user: &str, csrf: String) -> Result<(), StatusCode> {
    // One authority for admission, lookup and revocation. Never cache a
    // PostgreSQL session on a replica that cannot observe remote logouts.
    let inserted = if let Some(db) = &state.cluster {
        let db = db.clone();
        let token = token.to_owned();
        let user = user.to_owned();
        tokio::task::spawn_blocking(move || db.put_session(&token, &user, &csrf))
            .await.map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
    } else {
        let mut sessions = state.sessions.lock().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        insert_local_session(&mut sessions, token, user, csrf)
    };
    if inserted { Ok(()) } else { Err(StatusCode::TOO_MANY_REQUESTS) }
}

async fn session(headers:&HeaderMap,state:&AppConfig)->Option<(String,Session)> {
    let cookie=headers.get(header::COOKIE)?.to_str().ok()?;
    let token=cookie.split(';').find_map(|part|
        part.trim().strip_prefix("mb_session="))?;
    if token.len()!=64 || !token.bytes().all(|v|v.is_ascii_hexdigit()) {
        return None;
    }
    // In multi-replica mode PostgreSQL is authoritative for ALL sessions,
    // including logout/revocation. An in-memory token on another pod never
    // substitutes for a missing shared session.
    if let Some(db)=&state.cluster{
        // Never call synchronous postgres::Client inside a Tokio HTTP task:
        // postgres 0.19 spins its own runtime and panics on nested entry.
        let db=db.clone();
        let lookup=token.to_owned();
        return tokio::task::spawn_blocking(move||db.get_session(&lookup))
            .await.ok().and_then(Result::ok).flatten()
            .filter(|(user,_)|valid_session_principal(user,&state.name)).map(|(user,csrf)|
                (token.to_owned(),Session{user,csrf,
                    until:Instant::now()+Duration::from_secs(60)}));
    }
    let mut sessions=state.sessions.lock().ok()?;
    sessions.retain(|_,session|session.until>Instant::now());
    sessions.get(token).filter(|s|valid_session_principal(&s.user,&state.name))
        .cloned().map(|s|(token.to_owned(),s))
}
fn same_origin(headers:&HeaderMap,state:&AppConfig)->bool {
    headers.get(header::ORIGIN).and_then(|x|x.to_str().ok())==Some(state.origin.as_str())
}
fn secure_headers<R:IntoResponse>(response:R)->Response {
    let mut result=response.into_response();
    let h=result.headers_mut();
    h.insert(header::CACHE_CONTROL,"no-store".parse().unwrap());
    h.insert("x-frame-options","DENY".parse().unwrap());
    h.insert("x-content-type-options","nosniff".parse().unwrap());
    h.insert(header::CONTENT_SECURITY_POLICY,
       "default-src 'none'; style-src 'self'; script-src 'self'; connect-src 'self'; img-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'".parse().unwrap());
    result
}
// Public capability metadata only for authenticated sessions. This endpoint
// never exposes a resource profile, credential, grant, or implied job permission.
async fn plugin_catalog(State(state):State<AppState>,headers:HeaderMap)->Response {
    if session(&headers,&state.0).await.is_none(){
        return secure_headers(StatusCode::UNAUTHORIZED);
    }
    secure_headers(Json(json!({
        "plugins":multi_backup_core::plugins::CATALOG,
        "access_classification":"default_provisioning_not_authorization",
        "personal_resource_execution_enabled":false,
        "delegated_resource_execution_enabled":false
    })))
}
async fn health()->impl IntoResponse {(StatusCode::OK,"ok")}
async fn readiness(State(state):State<AppState>)->Response{
    if let Some(expected)=state.0.expected_storage_id.clone(){
        let root=state.0.root.clone();
        let identity=state.0.identity.clone();
        let verified=tokio::task::spawn_blocking(move||identity.is_some_and(|key|
            multi_backup_core::chunk_store::Store::open(&root,&key).is_ok_and(|s|s.storage_id()==expected))).await;
        if !matches!(verified,Ok(true)){return secure_headers(StatusCode::SERVICE_UNAVAILABLE);}
    }
    if let Some(db)=&state.0.cluster{
        let probe=db.clone();
        let healthy=tokio::task::spawn_blocking(move||probe.status()).await;
        if !matches!(healthy,Ok(Ok(_))){
            return secure_headers(StatusCode::SERVICE_UNAVAILABLE);
        }
    }
    secure_headers((StatusCode::OK,"ready"))
}
async fn css()->Response {
    ([(header::CONTENT_TYPE,"text/css; charset=utf-8")],
        include_str!("../public/app.css")).into_response()
}
async fn js()->Response {
    ([(header::CONTENT_TYPE,"application/javascript; charset=utf-8")],
        include_str!("../public/app.js")).into_response()
}
async fn login_page(State(state):State<AppState>)->Response {
    let link=if state.0.oidc.is_some(){
        r#"<p><a href="/oidc/start">Accedi con OpenID Connect / SSO</a></p>"#
    }else{""};
    secure_headers(Html(include_str!("../public/login.html")
        .replace("<!--MULTI_BACKUP_SSO-->",link)
        .replace("<!--MULTI_BACKUP_LXC_MOTD-->",if std::env::var("MULTI_BACKUP_LXC_APPLIANCE").as_deref()==Ok("true"){
            "<p class=\"muted\">Console CT / LXC console:<br><code>multi-backup-setup</code><br><code>multi-backup-enable-ssh</code></p>"
        }else{""})))
}
async fn do_login(State(state):State<AppState>,headers:HeaderMap,
                  Form(login):Form<Login>)->Response{
    if !same_origin(&headers,&state.0){return secure_headers(StatusCode::FORBIDDEN);}
    if login.username.is_empty()||login.username.len()>128||login.password.len()>1024 {
        return secure_headers(StatusCode::BAD_REQUEST);
    }
    {
        let Ok(mut failed)=state.0.failed_logins.lock() else {
            return secure_headers(StatusCode::INTERNAL_SERVER_ERROR);
        };
        failed.retain(|_,(then,_)|then.elapsed()<Duration::from_secs(900));
        if failed.get(&login.username).is_some_and(|(_,count)|*count>=5) {
            return secure_headers(StatusCode::TOO_MANY_REQUESTS);
        }
        if failed.len()>1024 {return secure_headers(StatusCode::TOO_MANY_REQUESTS);}
    }
    let local=PasswordHash::new(&state.0.password_hash).ok()
        .map(|hash|Argon2::default().verify_password(
            login.password.as_bytes(),&hash).is_ok()).unwrap_or(false)
        &&login.username==state.0.name;
    // The local admin name is always reserved; LDAP can never impersonate it.
    let ldap_valid=if !local && login.username!=state.0.name {
        if let Some(cfg)=state.0.ldap.clone(){
            let user=login.username.clone();
            let password=zeroize::Zeroizing::new(login.password.clone());
            tokio::task::spawn_blocking(move||cfg.authenticate(&user,&password))
                .await.ok().and_then(Result::ok).unwrap_or(false)
        }else{false}
    }else{false};
    if !local&&!ldap_valid {
        if let Ok(mut failed)=state.0.failed_logins.lock() {
            let item=failed.entry(login.username.clone()).or_insert((Instant::now(),0));
            item.1=item.1.saturating_add(1);
        }
        audit_actor(&state.0,"login_failed",&login.username);
        return secure_headers((StatusCode::UNAUTHORIZED,Html("Invalid credentials")));
    }
    if let Ok(mut failures)=state.0.failed_logins.lock(){
        failures.remove(&login.username);
    }
    let token=random_token();
    let csrf=random_token();
    let principal=login_principal(&login.username,local);
    if let Err(status) = admit_session(&state.0, &token, &principal, csrf).await {
        return secure_headers(status);
    }
    audit_actor(&state.0,if local{"login_local_success"}else{"login_ldaps_success"},&principal);
    let secure=if state.0.origin.starts_with("https://"){"; Secure"}else{""};
    let cookie=format!("mb_session={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age=28800{secure}");
    let mut response=Redirect::to("/").into_response();
    if let Ok(value)=cookie.parse(){response.headers_mut().insert(header::SET_COOKIE,value);}
    secure_headers(response)
}
#[derive(Deserialize)]
struct OidcReturn {code:Option<String>,state:Option<String>,error:Option<String>}
async fn oidc_start(State(state):State<AppState>)->Response{
    let Some(config)=state.0.oidc.clone() else {
        return secure_headers(StatusCode::NOT_FOUND);
    };
    let Ok((url,csrf,pending))=config.start().await else {
        audit(&state.0,"oidc_start_failed");
        return secure_headers(StatusCode::BAD_GATEWAY);
    };
    if let Some(db)=&state.0.cluster{
        // All replicas must recognize the SAME outstanding PKCE challenge.
        // Failure to commit is fatal; never fall back to replica-local state.
        let db=db.clone();
        let challenge=csrf.clone();
        let verifier=pending.verifier.clone();
        let nonce=pending.nonce.clone();
        if !matches!(tokio::task::spawn_blocking(move||
                db.put_oidc_pending(&challenge,&verifier,&nonce)).await,
                Ok(Ok(()))) {
            return secure_headers(StatusCode::SERVICE_UNAVAILABLE);
        }
    }else{
        let Ok(mut entries)=state.0.pending_oidc.lock() else {
            return secure_headers(StatusCode::INTERNAL_SERVER_ERROR);
        };
        entries.retain(|_,p|p.created.elapsed()<Duration::from_secs(600));
        if entries.len()>=100{return secure_headers(StatusCode::TOO_MANY_REQUESTS);}
        entries.insert(csrf.clone(),pending);
    }
    // Bind this OIDC state to the initiating browser, preventing login CSRF.
    let cookie=format!("mb_oidc_state={csrf}; Path=/oidc; Secure; HttpOnly; SameSite=Lax; Max-Age=600");
    let mut response=Redirect::temporary(&url).into_response();
    if let Ok(value)=cookie.parse(){response.headers_mut().insert(header::SET_COOKIE,value);}
    secure_headers(response)
}
async fn oidc_callback(State(state):State<AppState>,headers:HeaderMap,
    axum::extract::Query(params):axum::extract::Query<OidcReturn>)->Response{
    let Some(config)=state.0.oidc.clone() else {
        return secure_headers(StatusCode::NOT_FOUND);
    };
    if params.error.is_some(){return secure_headers(StatusCode::UNAUTHORIZED);}
    let Some(state_param)=params.state.filter(|s|s.len()>=16&&s.len()<=512) else {
        return secure_headers(StatusCode::UNAUTHORIZED);
    };
    if oidc_cookie_state(&headers).as_deref()!=Some(state_param.as_str()) {
        audit(&state.0,"oidc_browser_state_mismatch");
        return secure_headers(StatusCode::UNAUTHORIZED);
    }
    let Some(code)=params.code.filter(|s|!s.is_empty()&&s.len()<=8192) else {
        return secure_headers(StatusCode::UNAUTHORIZED);
    };
    let pending=if let Some(db)=&state.0.cluster{
        // Atomic DELETE..RETURNING enforces one-time consumption even when
        // callbacks race through different pods behind the load balancer.
        let db=db.clone();
        let challenge=state_param.clone();
        match tokio::task::spawn_blocking(move||
                db.take_oidc_pending(&challenge)).await{
            Ok(Ok(Some((verifier,nonce))))=>Some(Pending{
                verifier,nonce,created:Instant::now()
            }),
            Ok(Ok(None))=>None,
            _=>return secure_headers(StatusCode::SERVICE_UNAVAILABLE)
        }
    }else{
        let Ok(mut entries)=state.0.pending_oidc.lock() else {
            return secure_headers(StatusCode::INTERNAL_SERVER_ERROR);
        };
        entries.remove(&state_param)
    };
    let Some(pending)=pending else {
        audit(&state.0,"oidc_state_replay_rejected");
        return secure_headers(StatusCode::UNAUTHORIZED);
    };
    let subject=match config.complete(pending,code).await {
        Ok(subject)=>subject,
        Err(_)=>{
            audit(&state.0,"oidc_token_validation_failed");
            return secure_headers(StatusCode::UNAUTHORIZED);
        }
    };
    let cookie_id=random_token();
    let csrf=random_token();
    if let Err(status) = admit_session(&state.0, &cookie_id, &format!("oidc:{subject}"), csrf).await {
        return secure_headers(status);
    }
    audit_actor(&state.0,"login_oidc_success",&format!("oidc:{subject}"));
    let session_cookie=format!("mb_session={cookie_id}; Path=/; HttpOnly; SameSite=Lax; Max-Age=28800; Secure");
    let mut response=Redirect::to("/").into_response();
    if let Ok(value)=session_cookie.parse(){
        response.headers_mut().append(header::SET_COOKIE,value);
    }
    response.headers_mut().append(header::SET_COOKIE,
        "mb_oidc_state=; Path=/oidc; HttpOnly; Secure; SameSite=Lax; Max-Age=0".parse().unwrap());
    secure_headers(response)
}

async fn dashboard(State(state):State<AppState>,headers:HeaderMap)->Response {
    if let Some((_,auth))=session(&headers,&state.0).await {
        let page=include_str!("../public/index.html").replace("CSRF_TOKEN", &auth.csrf);
        secure_headers(Html(page))
    } else {secure_headers(Redirect::to("/login"))}
}
fn unauthorized()->(StatusCode,Json<Value>) {
    (StatusCode::UNAUTHORIZED,Json(json!({"error":"authentication_required"})))
}
async fn vault_store_status(State(state):State<AppState>,headers:HeaderMap)
    ->Result<Json<Value>,(StatusCode,Json<Value>)> {
    let actor=session(&headers,&state.0).await.ok_or_else(unauthorized)?.1;
    if actor.user!=state.0.name {return Err((StatusCode::FORBIDDEN,Json(json!({"error":"admin_required"}))));}
    let root=state.0.immutable_vault_root.as_ref().ok_or_else(||(
        StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"immutable_vault_not_configured"}))))?;
    let vault=root.clone();
    let value=tokio::task::spawn_blocking(move||vault.status()).await.map_err(|_|(StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"vault_worker_failed"}))))?.map_err(|_|(
        StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"immutable_vault_unavailable"}))))?;
    Ok(Json(value))
}
async fn vault_store_list(State(state):State<AppState>,headers:HeaderMap)
    ->Result<Json<Value>,(StatusCode,Json<Value>)> {
    let actor=session(&headers,&state.0).await.ok_or_else(unauthorized)?.1;
    if actor.user!=state.0.name {return Err((StatusCode::FORBIDDEN,Json(json!({"error":"admin_required"}))));}
    let root=state.0.immutable_vault_root.as_ref().ok_or_else(||(
        StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"immutable_vault_not_configured"}))))?;
    let vault=root.clone();
    let list=tokio::task::spawn_blocking(move||vault.list()).await.map_err(|_|(StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"vault_worker_failed"}))))?.map_err(|_|(
        StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"immutable_vault_read_failed"}))))?;
    Ok(Json(json!({"snapshots":list,"external_worm_verified":false})))
}
async fn vault_store_backup(State(state):State<AppState>,headers:HeaderMap)
    ->Result<Json<Value>,(StatusCode,Json<Value>)> {
    let actor=session(&headers,&state.0).await.ok_or_else(unauthorized)?.1;
    if actor.user!=state.0.name || !same_origin(&headers,&state.0) ||
        headers.get("x-csrf-token").and_then(|s|s.to_str().ok())!=Some(actor.csrf.as_str()) {
        return Err((StatusCode::FORBIDDEN,Json(json!({"error":"vault_write_denied"}))));
    }
    let root=state.0.immutable_vault_root.clone().ok_or_else(||(
        StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"immutable_vault_not_configured"}))))?;
    let source=state.0.root.clone();
    let task=tokio::task::spawn_blocking(move||root.backup(&source));
    let record=task.await.map_err(|_|(
        StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"vault_backup_worker_failed"}))))?
        .map_err(|_|(StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"vault_backup_failed"}))))?;
    audit_actor(&state.0,"immutable_vault_backup_created",&actor.user);
    Ok(Json(serde_json::to_value(record).unwrap_or(json!({"error":"serialization_failed"}))))
}
async fn vault_store_restore(State(state):State<AppState>,headers:HeaderMap,Json(req):Json<VaultRestore>)
    ->Result<Json<Value>,(StatusCode,Json<Value>)> {
    let actor=session(&headers,&state.0).await.ok_or_else(unauthorized)?.1;
    if actor.user!=state.0.name || !same_origin(&headers,&state.0) ||
        headers.get("x-csrf-token").and_then(|s|s.to_str().ok())!=Some(actor.csrf.as_str()) ||
        !state.0.security.can_restore(&actor.user,&state.0.name) ||
        !state.0.security.recovery_ok(&headers) {
        audit_actor(&state.0,"immutable_vault_restore_denied",&actor.user);
        return Err((StatusCode::FORBIDDEN,Json(json!({"error":"recovery_approval_required"}))));
    }
    let root=state.0.immutable_vault_root.clone().ok_or_else(||(
        StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"immutable_vault_not_configured"}))))?;
    let identity=state.0.identity.clone().ok_or_else(||(
        StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"vault_identity_not_configured"}))))?;
    fs::create_dir_all(&state.0.exports).map_err(|_|(
        StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"vault_restore_export_root_failed"}))))?;
    let dest=state.0.exports.join(format!("vault-restore-{}",&random_token()[..24]));
    let snapshot=req.id;
    let task_dest=dest.clone();
    let task=tokio::task::spawn_blocking(move||
        root.restore(&snapshot,&identity,&task_dest));
    let record=task.await.map_err(|_|(
        StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"vault_restore_worker_failed"}))))?
        .map_err(|_|(StatusCode::BAD_REQUEST,Json(json!({"error":"vault_restore_integrity_failed"}))))?;
    audit_actor(&state.0,"immutable_vault_restore_completed",&actor.user);
    Ok(Json(json!({"snapshot_id":record["id"],"files":record["files"],
        "new_restore_directory":dest.to_string_lossy(),"overwrote_existing":false})))
}


async fn s3_vault_status(State(state):State<AppState>,headers:HeaderMap)
    ->Result<Json<Value>,(StatusCode,Json<Value>)>{
    let actor=session(&headers,&state.0).await.ok_or_else(unauthorized)?.1;
    if actor.user!=state.0.name {
        return Err((StatusCode::FORBIDDEN,Json(json!({"error":"admin_required"}))));
    }
    let config=state.0.s3_vault_config.clone().ok_or_else(||(
        StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"s3_vault_not_configured"}))))?;
    let result=tokio::task::spawn_blocking(move||
        config.preflight()).await;
    result.map_err(|_|(StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"s3_worker_failed"}))))?
        .map_err(|_|(StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"s3_worm_preflight_failed"}))))?;
    Ok(Json(json!({"configured":true,"bucket_versioning":"Enabled",
        "object_lock":"COMPLIANCE","status":"preflight_pass",
        "external_worm_certified":false,"delete_supported":false})))
}
async fn s3_vault_backup(State(state):State<AppState>,headers:HeaderMap)
    ->Result<Json<Value>,(StatusCode,Json<Value>)>{
    let actor=session(&headers,&state.0).await.ok_or_else(unauthorized)?.1;
    if actor.user!=state.0.name || !same_origin(&headers,&state.0)
        || headers.get("x-csrf-token").and_then(|h|h.to_str().ok())!=Some(actor.csrf.as_str()){
        return Err((StatusCode::FORBIDDEN,Json(json!({"error":"s3_vault_backup_denied"}))));
    }
    let config=state.0.s3_vault_config.clone().ok_or_else(||(
        StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"s3_vault_not_configured"}))))?;
    let source=state.0.root.clone(); // Only server-owned data; never browser-supplied path.
    let result=tokio::task::spawn_blocking(move||
        {let scope=config.scope()?;config.backup(&source,&scope)}).await;
    let record=result.map_err(|_|(StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"s3_worker_failed"}))))?
        .map_err(|_|(StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"s3_backup_failed"}))))?;
    audit_actor(&state.0,"s3_worm_vault_backup_created",&actor.user);
    Ok(Json(serde_json::to_value(record).unwrap_or(json!({"error":"serialization_failed"}))))
}
async fn s3_vault_verify(State(state):State<AppState>,headers:HeaderMap,Json(req):Json<VaultRestore>)
    ->Result<Json<Value>,(StatusCode,Json<Value>)>{
    let actor=session(&headers,&state.0).await.ok_or_else(unauthorized)?.1;
    if actor.user!=state.0.name || !same_origin(&headers,&state.0)
        || headers.get("x-csrf-token").and_then(|h|h.to_str().ok())!=Some(actor.csrf.as_str()){
        return Err((StatusCode::FORBIDDEN,Json(json!({"error":"s3_verify_denied"}))));
    }
    let config=state.0.s3_vault_config.clone().ok_or_else(||(
        StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"s3_vault_not_configured"}))))?;
    let identity=state.0.identity.clone().ok_or_else(||(
        StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"vault_identity_not_configured"}))))?;
    let snapshot=req.id;
    let result=tokio::task::spawn_blocking(move||
        config.verify(&snapshot,&identity)).await;
    let record=result.map_err(|_|(StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"s3_worker_failed"}))))?
        .map_err(|_|(StatusCode::BAD_REQUEST,Json(json!({"error":"s3_verify_failed"}))))?;
    Ok(Json(serde_json::to_value(record).unwrap_or(json!({"error":"serialization_failed"}))))
}
async fn s3_vault_restore(State(state):State<AppState>,headers:HeaderMap,Json(req):Json<VaultRestore>)
    ->Result<Json<Value>,(StatusCode,Json<Value>)>{
    let actor=session(&headers,&state.0).await.ok_or_else(unauthorized)?.1;
    if actor.user!=state.0.name || !same_origin(&headers,&state.0)
        || headers.get("x-csrf-token").and_then(|h|h.to_str().ok())!=Some(actor.csrf.as_str())
        || !state.0.security.can_restore(&actor.user,&state.0.name)
        || !state.0.security.recovery_ok(&headers){
        audit_actor(&state.0,"s3_worm_vault_restore_denied",&actor.user);
        return Err((StatusCode::FORBIDDEN,Json(json!({"error":"recovery_approval_required"}))));
    }
    let config=state.0.s3_vault_config.clone().ok_or_else(||(
        StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"s3_vault_not_configured"}))))?;
    let identity=state.0.identity.clone().ok_or_else(||(
        StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"vault_identity_not_configured"}))))?;
    fs::create_dir_all(&state.0.exports).map_err(|_|(
        StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"s3_export_root_failed"}))))?;
    let destination=state.0.exports.join(format!("s3-vault-restore-{}",&random_token()[..24]));
    let target=destination.clone();
    let snapshot=req.id;
    let result=tokio::task::spawn_blocking(move||
        config.restore(&snapshot,&identity,&target)).await;
    let record=result.map_err(|_|(StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"s3_worker_failed"}))))?
        .map_err(|_|(StatusCode::BAD_REQUEST,Json(json!({"error":"s3_restore_failed"}))))?;
    audit_actor(&state.0,"s3_worm_vault_restore_completed",&actor.user);
    Ok(Json(json!({"snapshot_id":record.id,"files":record.files,
        "new_restore_directory":destination.to_string_lossy(),"overwrote_existing":false})))
}

async fn backups(State(state):State<AppState>,headers:HeaderMap)
    ->Result<Json<Value>,(StatusCode,Json<Value>)> {
    let auth=session(&headers,&state.0).await.ok_or_else(unauthorized)?.1;
    if !state.0.security.can_browse(&auth.user,&state.0.name) {
        return Err((StatusCode::FORBIDDEN,Json(json!({"error":"access_denied"}))));
    }
    let identity=state.0.identity.as_ref().ok_or_else(||(
        StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"vault_not_configured"}))))?;
    let store=multi_backup_core::chunk_store::Store::open(&state.0.root,identity)
        .map_err(|_|(StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"storage_unavailable"}))))?;
    if state.0.expected_storage_id.as_ref().is_some_and(|id|*id!=store.storage_id()){
        return Err((StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"storage_identity_changed"}))));
    }
    let list=store.list(identity).map_err(|_|(
        StatusCode::INTERNAL_SERVER_ERROR,Json(json!({"error":"manifest_verification_failed"}))))?;
    Ok(Json(json!({"backups":list.into_iter().map(|s|json!({
        "id":s.id,"label":s.label,
        "files":s.entries.into_iter().map(|f|json!({"path":f.path,"size":f.bytes})).collect::<Vec<_>>()
    })).collect::<Vec<_>>()})))
}
async fn export(State(state):State<AppState>,headers:HeaderMap,Json(req):Json<Export>)
    ->Result<Json<Value>,(StatusCode,Json<Value>)> {
    let auth=session(&headers,&state.0).await.ok_or_else(unauthorized)?.1;
    if !same_origin(&headers,&state.0) ||
       headers.get("x-csrf-token").and_then(|x|x.to_str().ok())!=Some(auth.csrf.as_str()) {
        return Err((StatusCode::FORBIDDEN,Json(json!({"error":"csrf_rejected"}))));
    }
    if !state.0.security.can_restore(&auth.user,&state.0.name) ||
       !state.0.security.recovery_ok(&headers) {
        audit_actor(&state.0,"recovery_approval_denied",&auth.user);
        return Err((StatusCode::FORBIDDEN,
            Json(json!({"error":"recovery_approval_required"}))));
    }
    let identity=state.0.identity.as_ref().ok_or_else(||(
        StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"vault_not_configured"}))))?;
    fs::create_dir_all(&state.0.exports).map_err(|_|(
        StatusCode::INTERNAL_SERVER_ERROR,Json(json!({"error":"export_root_unavailable"}))))?;
    let dir=state.0.exports.join(format!("export-{}",&random_token()[..24]));
    let store=multi_backup_core::chunk_store::Store::open(&state.0.root,identity)
        .map_err(|_|(StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"storage_unavailable"}))))?;
    if state.0.expected_storage_id.as_ref().is_some_and(|id|*id!=store.storage_id()){
        return Err((StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"storage_identity_changed"}))));
    }
    if req.selection.is_some() && req.selections.is_some() {
        return Err((StatusCode::BAD_REQUEST,Json(json!({"error":"ambiguous_selection"}))));
    }
    let selections=req.selections.unwrap_or_else(||req.selection.into_iter().collect());
    let result=store.restore_many(identity,&req.backup_id,&selections,&dir)
        .map_err(|_|(StatusCode::BAD_REQUEST,Json(json!({"error":"restore_failed_integrity_or_selection"}))))?;
    audit_actor(&state.0,"selective_export_completed",&auth.user);
    Ok(Json(json!({"files":result,"server_directory":dir.to_string_lossy()})))
}
#[derive(Deserialize)]
struct AuditFilter {
    offset:Option<usize>,
    limit:Option<usize>,
    query:Option<String>,
}
fn paginate_audit(rows:Vec<Value>,filter:&AuditFilter)->(usize,Vec<Value>){
    let query=filter.query.as_deref().unwrap_or("").to_lowercase();
    let matched:Vec<_>=rows.into_iter().filter(|row|{
        let event=row["event"].as_str().unwrap_or("").to_lowercase();
        let user=row["user"].as_str().unwrap_or("").to_lowercase();
        query.is_empty()||event.contains(&query)||user.contains(&query)
    }).collect();
    let count=matched.len();
    let page=matched.into_iter().rev()
        .skip(filter.offset.unwrap_or(0).min(100000))
        .take(filter.limit.unwrap_or(10).clamp(1,100)).collect();
    (count,page)
}
async fn security_status(State(state):State<AppState>,headers:HeaderMap)
    ->Result<Json<Value>,(StatusCode,Json<Value>)>{
    let auth=session(&headers,&state.0).await.ok_or_else(unauthorized)?.1;
    if auth.user!=state.0.name {
        return Err((StatusCode::FORBIDDEN,
            Json(json!({"error":"admin_required"}))));
    }
    // Do not disclose vault paths, network topology, secrets or key material.
    Ok(Json(json!({"hardened":state.0.security.hardened(),
        "private_gateway_required":state.0.security.private_gate_enabled(),
        "local_recovery_registry_enabled":state.0.expected_storage_id.is_some(),
        "recovery_approval_required":state.0.security.approval_enabled(),
        "vault_storage_write_api":state.0.immutable_vault_root.is_some(),
        "vault_delete_api":false,
        "vault_external_worm_verified":false,
        "remote_delete_api":false,
        "keys_or_internal_paths_exposed":false})))
}

async fn audit_list(State(state):State<AppState>,headers:HeaderMap,
    axum::extract::Query(filter):axum::extract::Query<AuditFilter>)
    ->Result<Json<Value>,(StatusCode,Json<Value>)>{
    let auth=session(&headers,&state.0).await.ok_or_else(unauthorized)?.1;
    if auth.user!=state.0.name{
        return Err((StatusCode::FORBIDDEN,Json(json!({"error":"admin_required"}))));
    }
    if filter.query.as_deref().unwrap_or("").len()>256 ||
       filter.offset.unwrap_or(0)>100000 {
        return Err((StatusCode::BAD_REQUEST,Json(json!({"error":"audit_filter_invalid"}))));
    }
    let mut rows=Vec::new();
    let unavailable = || (StatusCode::SERVICE_UNAVAILABLE, Json(json!({"error":"audit_store_unavailable"})));
    let opened = match audit_file(&state.0.audit, false) {
        Ok(file) => Some(file),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => return Err(unavailable()),
    };
    if let Some(log) = opened {
        use std::io::{BufRead, BufReader, Read};
        const LIMIT: u64 = 32 * 1024 * 1024;
        let size = log.metadata().map_err(|_| unavailable())?.len();
        if size > LIMIT { return Err(unavailable()); }
        let log = log.take(size);
        for record in BufReader::new(log).lines(){
            let record=record.map_err(|_|(StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({"error":"audit_read_failed"}))))?;
            if record.len()>8192 {
                return Err((StatusCode::SERVICE_UNAVAILABLE,
                    Json(json!({"error":"audit_record_oversized"}))));
            }
            let row:Value=serde_json::from_str(&record).map_err(|_|(
                StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"audit_record_corrupt"}))))?;
            rows.push(row);
        }
    }
    let (total,events)=paginate_audit(rows,&filter);
    Ok(Json(json!({"total":total,"offset":filter.offset.unwrap_or(0),
        "limit":filter.limit.unwrap_or(10).clamp(1,100),"events":events})))
}

async fn smtp_status(State(state):State<AppState>,headers:HeaderMap)
    ->Result<Json<Value>,(StatusCode,Json<Value>)>{
    if session(&headers,&state.0).await.is_none(){return Err(unauthorized());}
    Ok(Json(json!({"configured":state.0.smtp.is_some(),
        "tls":state.0.smtp.as_ref().map(|v|v.protocol())})))
}
async fn smtp_test(State(state):State<AppState>,headers:HeaderMap)
    ->Result<Json<Value>,(StatusCode,Json<Value>)>{
    let auth=session(&headers,&state.0).await.ok_or_else(unauthorized)?.1;
    if !same_origin(&headers,&state.0)||
        headers.get("x-csrf-token").and_then(|s|s.to_str().ok())!=Some(auth.csrf.as_str()){
        return Err((StatusCode::FORBIDDEN,Json(json!({"error":"csrf_rejected"}))));
    }
    if auth.user!=state.0.name {
        return Err((StatusCode::FORBIDDEN,Json(json!({"error":"admin_required"}))));
    }
    {
        let mut last=state.0.last_smtp_test.lock().map_err(|_|(
            StatusCode::INTERNAL_SERVER_ERROR,Json(json!({"error":"state_unavailable"}))))?;
        if last.is_some_and(|then|then.elapsed()<Duration::from_secs(60)) {
            return Err((StatusCode::TOO_MANY_REQUESTS,Json(json!({"error":"smtp_test_rate_limited"}))));
        }
        *last=Some(Instant::now());
    }
    let cfg=state.0.smtp.clone().ok_or_else(||(
        StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"smtp_not_configured"}))))?;
    let outcome=tokio::task::spawn_blocking(move||{
        cfg.send_notice("Multi Backup - test SMTP(S)",
            "Invio di verifica Multi Backup: TLS SMTP abilitato.").map_err(|e|e.to_string())
    }).await;
    match outcome{
        Ok(Ok(()))=>{
            audit(&state.0,"smtp_test_delivered");
            Ok(Json(json!({"sent":true})))
        },
        _=>{
            audit(&state.0,"smtp_test_failed");
            Err((StatusCode::BAD_GATEWAY,Json(json!({"error":"smtp_send_failed"}))))
        }
    }
}

async fn logout(State(state):State<AppState>,headers:HeaderMap)->Response {
    if let Some((token,s))=session(&headers,&state.0).await {
        if same_origin(&headers,&state.0) &&
            headers.get("x-csrf-token").and_then(|x|x.to_str().ok())==Some(s.csrf.as_str()) {
            if let Some(db)=&state.0.cluster{
                let db=db.clone();
                let to_delete=token.clone();
                if !matches!(tokio::task::spawn_blocking(move||
                        db.delete_session(&to_delete)).await, Ok(Ok(()))) {
                    return secure_headers(StatusCode::SERVICE_UNAVAILABLE);
                }
            }
            if let Ok(mut sessions)=state.0.sessions.lock(){sessions.remove(&token);}
            audit_actor(&state.0,"logout",&s.user);
            let mut result=Redirect::to("/login").into_response();
            result.headers_mut().insert(header::SET_COOKIE,
                "mb_session=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0".parse().unwrap());
            return secure_headers(result);
        }
    }
    secure_headers(StatusCode::FORBIDDEN)
}
fn read_hash(path:&str)->Result<String,Box<dyn std::error::Error+Send+Sync>> {
    let meta=fs::symlink_metadata(path)?;
    if !meta.file_type().is_file() || meta.len()>512 {
        return Err("Unsafe password hash file".into());
    }
    let hash=fs::read_to_string(path)?.trim().to_string();
    PasswordHash::new(&hash).map_err(|_|"Invalid Argon2 PHC hash")?;
    Ok(hash)
}
#[tokio::main]
async fn main()->Result<(),Box<dyn std::error::Error+Send+Sync>> {
    if std::env::args().any(|x|x=="--version"){
        println!("multi-backup-server {}-r066-native-preview (build {})",
            env!("CARGO_PKG_VERSION"),option_env!("GITHUB_SHA").unwrap_or("local"));
        return Ok(());
    }
    if std::env::args().any(|x|x=="hash-password") {
        let password=rpassword::prompt_password("Admin password (>=12 chars): ")?;
        if password.len()<12{return Err("Password too short".into());}
        let salt=SaltString::generate(&mut argon2::password_hash::rand_core::OsRng);
        println!("{}",Argon2::default().hash_password(password.as_bytes(),&salt)?);
        return Ok(());
    }
    if std::env::args().any(|s|s=="monitor-snmp-status"){
        tokio::task::spawn_blocking(monitoring::snmp_status).await??;
        return Ok(());
    }
    let args:Vec<String>=std::env::args().skip(1).collect();
    if args.first().is_some_and(|s|s=="list-endpoint-transfers"){
        if args.len()!=1{return Err("Usage: multi-backup-server list-endpoint-transfers".into());}
        tokio::task::spawn_blocking(move||->Result<(),Box<dyn std::error::Error+Send+Sync>>{
            let db=cluster::Database::configured()?.ok_or("Cluster DB not configured")?;
            println!("{}",serde_json::to_string_pretty(&db.external_transfers()?)?);Ok(())
        }).await??;return Ok(());
    }
    if args.first().is_some_and(|s|s=="release-endpoint-transfer"){
        if args.len()!=3||args[2]!="FENCED"{return Err("Usage: multi-backup-server release-endpoint-transfer TICKET FENCED (all owning processes stopped and I/O verified terminated)".into());}
        tokio::task::spawn_blocking(move||->Result<(),Box<dyn std::error::Error+Send+Sync>>{
            let db=cluster::Database::configured()?.ok_or("Cluster DB not configured")?;
            if !db.release_external(&args[1])?{return Err("Unknown transfer ticket".into());}
            println!("Released explicitly fenced external transfer");Ok(())
        }).await??;return Ok(());
    }
    if args.first().is_some_and(|s|s=="configure-endpoint-budget"){
        if args.len()<5{return Err("Usage: multi-backup-server configure-endpoint-budget source|destination GROUP MAX_JOBS|- MAX_LOGICAL_BPS|- [ALIAS ...] (both '-' and no aliases removes policy)".into());}
        let jobs=if args[3]=="-"{None}else{Some(args[3].parse::<i32>()?)};
        let rate=if args[4]=="-"{None}else{Some(args[4].parse::<i64>()?)};
        tokio::task::spawn_blocking(move||->Result<(),Box<dyn std::error::Error+Send+Sync>>{
            let db=cluster::Database::configured()?.ok_or("Cluster DB not configured")?;
            db.configure_endpoint_budget(&args[1],&args[2],jobs,rate,&args[5..])?;
            println!("Updated aggregate endpoint admission policy");
            Ok(())
        }).await??;
        return Ok(());
    }
    if args.first().is_some_and(|s|s=="configure-storage-budget"){
        if args.len()!=4{return Err("Usage: multi-backup-server configure-storage-budget STORAGE_ID MAX_JOBS MAX_LOGICAL_INPUT_BPS".into());}
        let storage=args[1].clone();let jobs=args[2].parse::<i32>()?;let rate=args[3].parse::<i64>()?;
        tokio::task::spawn_blocking(move||->Result<(),Box<dyn std::error::Error+Send+Sync>>{
            let db=cluster::Database::configured()?.ok_or("Cluster DB not configured")?;
            db.configure_storage_budget(&storage,jobs,rate)?;
            println!("Configured aggregate storage admission policy");
            Ok(())
        }).await??;
        return Ok(());
    }
    if args.first().is_some_and(|s|s=="recover-local-storage"){
        if args.len()!=5||args[4]!="FENCED"{return Err("Usage: multi-backup-server recover-local-storage STORAGE_ID OLD_REPLICA NEW_REPLICA FENCED (both servers stopped; exclusive disk attachment)".into());}
        tokio::task::spawn_blocking(move||->Result<(),Box<dyn std::error::Error+Send+Sync>>{
            let registry=multi_backup_core::local_recovery::Registry::load(&PathBuf::from(std::env::var_os("MULTI_BACKUP_LOCAL_RECOVERY_REGISTRY").ok_or("Missing recovery registry")?))?;
            let key=PathBuf::from(std::env::var_os("MULTI_BACKUP_AGE_IDENTITY_FILE").ok_or("Missing original age identity")?);
            let report=registry.discover(&key)?;
            let context=cluster_worker::RecoveryContext{report,identity:key,primary_alias:std::env::var("MULTI_BACKUP_CLUSTER_CATALOG_STORAGE_ID").ok()};
            let entity=context.report.entities.iter().find(|e|e.kind==multi_backup_core::local_recovery::Kind::Store&&context.matches_store(&args[1],&e.id)).ok_or("No authenticated registered store for this cluster ID")?;
            let (path,id)=context.report.resolve_checked(&entity.previous_path,multi_backup_core::local_recovery::Kind::Store,&context.identity)?;
            if !context.matches_store(&args[1],&id){return Err("Storage identity mismatch".into());}
            let store=multi_backup_core::chunk_store::Store::open(&path,&context.identity)?;
            for snapshot in store.list(&context.identity)?{
                if !store.verify(&context.identity,&snapshot.id)?.healthy{return Err("Store contains an unhealthy snapshot; transfer blocked".into());}
            }
            let db=cluster::Database::configured()?.ok_or("Cluster DB not configured")?;
            let count=db.transfer_local_storage(&args[1],&args[2],&args[3],true,&|lease|context.validate_local_job(lease))?;
            println!("Transferred authenticated local storage; {count} pending job specifications checked. Quarantined jobs remain quarantined.");
            Ok(())
        }).await??;
        return Ok(());
    }
    let name=std::env::var("MULTI_BACKUP_ADMIN_USER")?;
    if !valid_admin_name(&name){return Err("Local administrator name must be nonempty and outside external identity namespaces".into());}
    let hash=read_hash(&std::env::var("MULTI_BACKUP_ADMIN_HASH_FILE")?)?;
    let origin=std::env::var("MULTI_BACKUP_PUBLIC_ORIGIN")?;
    if !origin.starts_with("https://") && origin!="http://127.0.0.1:8080" {
        return Err("Production MUST use an HTTPS public origin".into());
    }
    let mut root=PathBuf::from(std::env::var("MULTI_BACKUP_DATA_ROOT")
        .unwrap_or_else(|_|"/data/backups".into()));
    let exports=PathBuf::from(std::env::var("MULTI_BACKUP_EXPORT_ROOT")
        .unwrap_or_else(|_|"/data/exports".into()));
    let identity=std::env::var_os("MULTI_BACKUP_AGE_IDENTITY_FILE").map(PathBuf::from);
    let local_vault=multi_backup_core::local_vault_broker::LocalVault::from_env()?;
    let mut immutable_vault_root=std::env::var_os("MULTI_BACKUP_IMMUTABLE_VAULT_ROOT").map(PathBuf::from)
        .or_else(||local_vault.as_ref().map(|p|p.root().to_path_buf()));
    let mut expected_storage_id=None;
    let mut recovery_context=None;
    // Opt-in registry: discover only before registering a replica or starting workers.
    // Missing, duplicate, inaccessible or wrong-key entities fail startup rather
    // than falling back to an empty directory or a different valid store.
    if let Some(registry_path)=std::env::var_os("MULTI_BACKUP_LOCAL_RECOVERY_REGISTRY"){
        let key=identity.clone().ok_or("Local recovery requires the original age identity")?;
        let report=tokio::task::spawn_blocking(move||{
            let registry=multi_backup_core::local_recovery::Registry::load(&PathBuf::from(registry_path))?;
            registry.discover(&key)
        }).await??;
        eprintln!("Local storage reconciliation: {}",serde_json::to_string(&report)?);
        let resolved=report.primary_root()?.to_path_buf();
        expected_storage_id=Some(report.primary_id()?.to_string());
        if let Some(vault)=immutable_vault_root.as_mut(){*vault=report.remap_registered(vault)?;}
        root=resolved;
        recovery_context=Some(cluster_worker::RecoveryContext{
            report,identity:identity.clone().ok_or("Missing recovery identity")?,
            primary_alias:std::env::var("MULTI_BACKUP_CLUSTER_CATALOG_STORAGE_ID").ok()
        });
    }
    if let Some(vault_root)=&immutable_vault_root {
        // Independent filesystem is an operator responsibility. Never allow
        // vault and live backup store to overlap, even by symlink aliases.
        let vault=fs::canonicalize(vault_root)?;
        let live=fs::canonicalize(&root)?;
        if vault.starts_with(&live)||live.starts_with(&vault){
            return Err("Immutable vault and live store must be disjoint".into());
        }
        let provision=local_vault.as_ref().ok_or("Legacy local vault root requires signed provision")?;
        if provision.root()!=vault{return Err("Relocated vault requires updated approved signed profile".into());}
        let check=provision.clone();
        tokio::task::spawn_blocking(move||check.status()).await??;
    }
    let immutable_vault_root=local_vault;
    let s3_vault_config=signed_worm::Provision::from_env("MULTI_BACKUP_S3_VAULT_SIGNED_CONFIG","MULTI_BACKUP_S3_VAULT_CONFIG")?;
    if let Some(p)=&s3_vault_config{p.require_disjoint(&root)?;}
    let audit=PathBuf::from(std::env::var("MULTI_BACKUP_AUDIT_LOG")
        .unwrap_or_else(|_|"/data/audit/events.jsonl".into()));
    // The postgres 0.19 synchronous client internally blocks on a Tokio
    // runtime. Running it on the async server thread would attempt to
    // nest a runtime and panic in every clustered Kubernetes Pod.
    // All synchronous cluster bootstrap I/O must use blocking workers.
    let cluster=tokio::task::spawn_blocking(cluster::Database::configured).await??;
    let agent_proxy_key=std::env::var_os("MULTI_BACKUP_AGENT_PROXY_SECRET_FILE")
        .map(|location|->Result<Zeroizing<String>,Box<dyn std::error::Error+Send+Sync>>{
            let path=PathBuf::from(location);
            let meta=fs::symlink_metadata(&path)?;
            if !meta.file_type().is_file() || meta.len()>256 {
                return Err("Unsafe trusted HTTPS proxy key file".into());
            }
            #[cfg(unix)] {
                use std::os::unix::fs::PermissionsExt;
                if meta.permissions().mode()&0o077!=0{
                    return Err("Agent proxy key must be owner-read only".into());
                }
            }
            let secret=fs::read_to_string(&path)?.trim().to_owned();
            if secret.len()<64||secret.len()>256 {
                return Err("Trusted HTTPS proxy secret must be 64+ chars".into());
            }
            Ok(Zeroizing::new(secret))
        }).transpose()?;
    // An agent endpoint is never enabled without an explicitly verified
    // public HTTPS origin AND an independent secret injected by trusted proxy.
    if agent_proxy_key.is_some() && (!origin.starts_with("https://")||cluster.is_none()){
        return Err("Agent API requires HTTPS origin and shared DB".into());
    }
    if let Some(db)=&cluster {
        let replica=std::env::var("MULTI_BACKUP_REPLICA_ID")
            .map_err(|_|"Cluster requires a stable, unique replica ID")?;
        let budget=std::env::var("MULTI_BACKUP_REPLICA_MAX_JOBS")
            .unwrap_or_else(|_|"4".into()).parse::<u16>()?;
        if !(1..=64).contains(&budget){
            return Err("Replica capacity must be in the range 1..64".into());
        }
        let accessible=std::env::var("MULTI_BACKUP_CLUSTER_STORAGE_IDS")
            .unwrap_or_default().split(',').filter(|s|!s.is_empty())
            .map(str::to_owned).collect::<Vec<_>>();
        // Initial replica registration is synchronous PostgreSQL I/O too.
        // Fail startup if registration fails; never silently run unregistered.
        let initial_db=db.clone();
        let initial_id=replica.clone();
        let initial_stores=accessible.clone();
        tokio::task::spawn_blocking(move||
            initial_db.heartbeat_replica(&initial_id,budget,&initial_stores)).await??;
        if std::env::var("MULTI_BACKUP_CLUSTER_EXECUTOR").ok().as_deref()==Some("enabled"){
            // Fail startup instead of silently registering a replica that
            // admits more work than its configured native executor permits.
            let raw=std::env::var("MULTI_BACKUP_CLUSTER_MAX_ACTIVE_JOBS").ok();
            cluster_worker::validate_capacity_against_advertised(budget,raw.as_deref())?;
            // Explicit opt-in only: shared filesystem jobs can be processed by
            // any replica. Local filesystems stay pinned to their owner.
            // Fencing of commits after lease loss is still an RC requirement.
            tokio::spawn(cluster_worker::spawn(db.clone(),replica.clone(),recovery_context.clone()));
        }
        // Bare metal and Kubernetes share the same PostgreSQL inventory.
        // Each replica publishes only its own cryptographically decoded local
        // metadata; do not assume that a remote node-local filesystem is mounted.
        if let Ok(storage_id)=std::env::var("MULTI_BACKUP_CLUSTER_CATALOG_STORAGE_ID"){
            if !accessible.contains(&storage_id){
                return Err("Catalog storage ID must match replica's declared storage IDs".into());
            }
            let key=identity.clone().ok_or("Cluster backup inventory needs an age identity")?;
            let catalog_db=db.clone();
            let catalog_root=root.clone();
            let catalog_replica=replica.clone();
            let catalog_expected=expected_storage_id.clone();
            tokio::spawn(async move{
                let mut timer=tokio::time::interval(Duration::from_secs(60));
                loop {
                    timer.tick().await;
                    let db=catalog_db.clone();
                    let root=catalog_root.clone();
                    let key=key.clone();
                    let id=catalog_replica.clone();
                    let store_id=storage_id.clone();
                    let expected=catalog_expected.clone();
                    let result=tokio::task::spawn_blocking(move||{
                        let store=multi_backup_core::chunk_store::Store::open(&root,&key)?;
                        if expected.as_ref().is_some_and(|id|*id!=store.storage_id()){return Err("Catalog storage identity changed".into());}
                        let entries=store.list(&key)?.into_iter().map(|b|json!({
                            "id":b.id,"label":b.label,
                            "files":b.entries.into_iter()
                                .map(|f|json!({"path":f.path,"size":f.bytes}))
                                .collect::<Vec<_>>()
                        })).collect::<Vec<_>>();
                        db.publish_backups(&id,&store_id,&entries)
                    }).await;
                    if !matches!(result,Ok(Ok(()))){
                        eprintln!("Cluster catalog refresh failed (not publishing false metadata)");
                    }
                }
            });
        }
        // PostgreSQL policy, leases and history are shared across ALL
        // physical hosts and Kubernetes replicas. Claiming a scheduled DB
        // backup is single-writer, atomic and only uses verified S3 WORM.
        if internal_db_backup::backup_configured() {
            internal_db_backup::require_ready()?;
            tokio::spawn(internal_db_backup::spawn(db.clone(),replica.clone()));
        } else {
            let verify=db.clone();
            let enabled=tokio::task::spawn_blocking(move||
                verify.db_backup_dashboard()).await??;
            if enabled["enabled"].as_bool()==Some(true){
                return Err("Scheduled DB backups enabled but S3 WORM config is unavailable".into());
            }
        }
        let db=db.clone();
        tokio::spawn(async move {
            let mut beat=tokio::time::interval(std::time::Duration::from_secs(20));
            loop {
                beat.tick().await;
                let local=db.clone();
                let id=replica.clone();
                let stores=accessible.clone();
                let result=tokio::task::spawn_blocking(move||
                    local.heartbeat_replica(&id,budget,&stores)).await;
                if !matches!(result,Ok(Ok(()))){
                    eprintln!("Cluster heartbeat failed; node will expire from dispatch");
                }
            }
        });
    }
    let security=SecurityPolicy::from_env(&origin)?;
    // Cloud explorer config is an operator-owned secret, never user-supplied.
    // The browser is read-only unless *both* an HTTPS-hardened gateway and
    // explicit write/delete feature gates are enabled at server boot.
    let cloud_config=std::env::var_os("MULTI_BACKUP_CLOUD_RCLONE_CONFIG").map(PathBuf::from);
    let cloud_write_enabled=std::env::var("MULTI_BACKUP_CLOUD_WRITE_ENABLED")
        .ok().as_deref()==Some("1");
    let cloud_delete_enabled=std::env::var("MULTI_BACKUP_CLOUD_DELETE_ENABLED")
        .ok().as_deref()==Some("1");
    let cloud_recovery_enabled=std::env::var("MULTI_BACKUP_CLOUD_RECOVERY_ENABLED")
        .ok().as_deref()==Some("1");
    if cloud_recovery_enabled &&
       (!security.hardened() || cloud_config.is_none() || identity.is_none()) {
        return Err("Cloud recovery requires hardened HTTPS, rclone config and age identity".into());
    }
    if cloud_write_enabled || cloud_delete_enabled {
        if !security.hardened() || cloud_config.is_none() ||
           (cloud_delete_enabled && !cloud_write_enabled) {
            return Err("Cloud writes/deletes require explicit config and hardened HTTPS security".into());
        }
    }
    if let Some(ref cfg)=cloud_config {
        let meta=fs::symlink_metadata(cfg)?;
        if !meta.file_type().is_file(){return Err("Cloud rclone config must be ordinary file".into())}
        #[cfg(unix)]{
            use std::os::unix::fs::PermissionsExt;
            if meta.permissions().mode()&0o077!=0 {
                return Err("Cloud rclone config must be chmod 0600".into());
            }
        }
        let configured=multi_backup_core::cloud_drive::configured(cfg)?;
        if configured.is_empty(){return Err("No supported cloud remotes in private rclone config".into())}
    }
    let smtp=SmtpConfig::from_env()?;
    let dav=DavConfig::from_env(&origin)?;
    let ldap=LdapConfig::from_env()?;
    let oidc=OidcConfig::from_env(&origin)?;
    let state=AppState(Arc::new(AppConfig {
        name,password_hash:hash,origin,security,cloud_config,
        cloud_write_enabled,cloud_delete_enabled,cloud_recovery_enabled,
        root,expected_storage_id,exports,identity,immutable_vault_root,s3_vault_config,audit,smtp,dav,ldap,oidc,
        pending_oidc:Mutex::new(HashMap::new()),
        sessions:Mutex::new(HashMap::new()),
        failed_logins:Mutex::new(HashMap::new()),
        last_smtp_test:Mutex::new(None),
        cluster,agent_proxy_key,
    }));
    dynamic_inventory::start(state.0.cluster.is_some()).await?;
    let update_path=std::env::var_os("MULTI_BACKUP_UPDATE_SETTINGS_FILE").map(PathBuf::from)
        .unwrap_or_else(||state.0.root.parent().unwrap_or(std::path::Path::new("/data")).join("update-settings.json"));
    // An unavailable notification configuration must never prevent offline backup.
    if release_status::start(update_path).is_err(){eprintln!("Release notifications unavailable; local operation unaffected");}
    monitoring::start(state.clone()).await?;
    let app=Router::new().route("/healthz",get(health)).route("/readyz",get(readiness))
        .route("/login",get(login_page).post(do_login))
        .route("/oidc/start",get(oidc_start))
        .route("/oidc/callback",get(oidc_callback))
        .route("/",get(dashboard))
        .route("/app.css",get(css)).route("/app.js",get(js))
        .route("/api/plugins/catalog",get(plugin_catalog))
        .route("/api/plugins/dynamic",get(dynamic_inventory::inventory))
        .route("/api/plugins/dynamic/rescan",post(dynamic_inventory::rescan))
        .route("/api/plugins/dynamic/tasks",get(dynamic_inventory::tasks))
        .route("/api/plugins/dynamic/tasks/:id/run",post(dynamic_inventory::run))
        .route("/api/plugins/dynamic/jobs/:id",get(dynamic_inventory::job_status))
        .route("/api/updates/status",get(release_status::status))
        .route("/api/updates/settings",post(release_status::settings))
        .route("/api/backups",get(backups))
        .route("/api/cloud/remotes",get(cloud_api::remotes))
        .route("/api/cloud/list",get(cloud_api::list))
        .route("/api/cloud/download",get(cloud_api::download))
        .route("/api/cloud/upload",post(cloud_api::upload)
            .layer(cloud_api::upload_body_limit()))
        .route("/api/cloud/delete",post(cloud_api::delete))
        .route("/api/cloud/backup/inspect",post(cloud_api::inspect_backup)
            .layer(cloud_api::recovery_body_limit()))
        .route("/api/cloud/backup/restore",post(cloud_api::restore_backup)
            .layer(cloud_api::recovery_body_limit()))
        .route("/api/s3-vault/status",get(s3_vault_status))
        .route("/api/s3-vault/backup",post(s3_vault_backup))
        .route("/api/s3-vault/verify",post(s3_vault_verify))
        .route("/api/s3-vault/restore",post(s3_vault_restore))
        .route("/api/vault-store/status",get(vault_store_status))
        .route("/api/vault-store/list",get(vault_store_list))
        .route("/api/vault-store/backup",post(vault_store_backup))
        .route("/api/vault-store/restore",post(vault_store_restore))
        .route("/dav/:id",axum::routing::any(dav::root))
        .route("/dav/:id/",axum::routing::any(dav::root))
        .route("/dav/:id/*path",axum::routing::any(dav::file))
        .route("/api/export",post(export))
        .route("/api/audit",get(audit_list))
        .route("/api/cluster/status",get(agent_api::cluster_status))
        .route("/api/cluster/endpoint-budgets",get(agent_api::endpoint_budgets).post(agent_api::change_endpoint_budget))
        .route("/api/cluster/backups",get(agent_api::cluster_backups))
        .route("/api/internal-db/status",get(agent_api::internal_db_backup_status))
        .route("/api/internal-db/policy",post(agent_api::internal_db_backup_policy))
        .route("/api/internal-db/backup",post(agent_api::internal_db_backup_now))
        .route("/api/monitoring/tokens",get(monitoring::tokens).post(monitoring::issue))
        .route("/api/monitoring/tokens/revoke",post(monitoring::revoke))
        .route("/api/cluster/storage",post(agent_api::register_storage))
        .route("/api/cluster/jobs",post(agent_api::enqueue_cluster))
        .route("/api/cluster/jobs/recover",post(agent_api::recover_cluster_job))
        .route("/api/agents/admin/list",get(agent_api::list_agents))
        .route("/api/agents/admin/enroll",post(agent_api::enroll))
        .route("/api/agents/admin/approve",post(agent_api::approve))
        .route("/api/agents/admin/revoke",post(agent_api::revoke))
        .route("/api/agents/admin/enqueue",post(agent_api::enqueue_pull))
        .route("/api/agents/admin/profile",post(agent_api::approve_profile))
        .route("/api/agents/admin/limits",post(agent_api::update_agent_limits))
        .route("/api/agents/policy",get(agent_api::policy))
        .route("/api/agents/poll",get(agent_api::poll))
        .route(multi_backup_core::agent_protocol::copy::ROUTE,post(agent_api::reconcile))
        .route("/api/agents/upload",
            post(agent_api::upload).layer(axum::extract::DefaultBodyLimit::disable()))
        .route("/api/security/status",get(security_status))
        .route("/api/smtp/status",get(smtp_status))
        .route("/api/smtp/test",post(smtp_test))
        .route("/logout",post(logout))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),security::enforce_gateway))
        .with_state(state);
    let bind=std::env::var("MULTI_BACKUP_BIND").unwrap_or_else(|_|"0.0.0.0:8080".into());
    let listener=tokio::net::TcpListener::bind(bind.parse::<SocketAddr>()?).await?;
    axum::serve(listener,app).await?;
    Ok(())
}

#[cfg(test)]
mod security_tests{
    use super::*;
    #[test]
    fn expired_sessions_do_not_exhaust_login_capacity() {
        let mut rows = HashMap::new();
        for n in 0..SESSION_LIMIT {
            assert!(insert_local_session(&mut rows, &n.to_string(), "admin", random_token()));
        }
        assert!(!insert_local_session(&mut rows, "extra", "admin", random_token()));
        rows.get_mut("0").unwrap().until = Instant::now();
        assert!(insert_local_session(&mut rows, "extra", "admin", random_token()));
        assert!(!rows.contains_key("0"));
        assert_eq!(rows.len(), SESSION_LIMIT);
    }

    #[cfg(unix)]
    #[test]
    fn audit_reads_and_appends_reject_links_and_public_files() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("audit");
        let alias = root.path().join("other");
        audit_file(&path, true).unwrap().write_all(b"{}\n").unwrap();
        assert!(audit_file(&path, false).is_ok());
        symlink(&path, &alias).unwrap();
        for write in [false, true] { assert!(audit_file(&alias, write).is_err()); }
        fs::remove_file(&alias).unwrap();
        fs::hard_link(&path, &alias).unwrap();
        for write in [false, true] { assert!(audit_file(&path, write).is_err()); }
        fs::remove_file(alias).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        for write in [false, true] { assert!(audit_file(&path, write).is_err()); }
        assert_eq!(fs::read(path).unwrap(), b"{}\n");
    }

    #[test]
    fn external_identities_cannot_collide_with_local_admin_or_legacy_sessions(){
        assert!(valid_admin_name("admin"));
        assert!(!valid_admin_name("oidc:alice"));
        assert!(!valid_admin_name("ldap:alice"));
        assert!(!valid_admin_name(" admin"));
        assert_eq!(login_principal("admin",true),"admin");
        assert_eq!(login_principal("alice",false),"ldap:alice");
        assert!(valid_session_principal("admin","admin"));
        assert!(valid_session_principal("ldap:alice","admin"));
        assert!(valid_session_principal("oidc:alice","admin"));
        assert!(!valid_session_principal("alice","admin"));
        assert!(!valid_session_principal("ldap:","admin"));
        assert!(!valid_session_principal("oidc:alice","oidc:alice"));
    }
    #[test]
    fn oidc_browser_binding_rejects_missing_or_untrusted_cookie(){
        let mut headers=HeaderMap::new();
        assert!(oidc_cookie_state(&headers).is_none());
        headers.insert(header::COOKIE,
            "extra=a; mb_oidc_state=abcdefgh12345678; more=x".parse().unwrap());
        assert_eq!(oidc_cookie_state(&headers).as_deref(),Some("abcdefgh12345678"));
        headers.insert(header::COOKIE,"mb_oidc_state=../../".parse().unwrap());
        assert!(oidc_cookie_state(&headers).is_none());
    }
}

#[cfg(test)]
mod audit_tests {
    use super::*;
    #[test]
    fn pagination_is_recent_first_and_search_filters_actor_or_event(){
        let rows=vec![
            json!({"event":"login_failed","user":"alice"}),
            json!({"event":"backup_restore","user":"bob"}),
            json!({"event":"login_success","user":"alice"})
        ];
        let (total,page)=paginate_audit(rows.clone(),&AuditFilter{
            offset:Some(0),limit:Some(1),query:Some("alice".into())});
        assert_eq!(total,2);
        assert_eq!(page[0]["event"],"login_success");
        let (total,page)=paginate_audit(rows,&AuditFilter{
            offset:Some(1),limit:Some(1),query:None});
        assert_eq!(total,3);
        assert_eq!(page[0]["event"],"backup_restore");
    }
}
