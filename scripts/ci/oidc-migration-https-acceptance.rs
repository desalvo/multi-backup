//! Loopback-only test harness for the disposable OIDC migration.
//! Actual TLS sockets and production route handlers; no external IdP or credentials.
use super::*;
use axum::{
    extract::{Form, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
    Json, Router,
};
use aws_lc_rs::{rand::SystemRandom,signature::{EcdsaKeyPair,KeyPair,ECDSA_P256_SHA256_FIXED_SIGNING}};
use base64::engine::general_purpose::STANDARD;
use serde_json::{json,Value};
use std::{
    collections::HashMap,fs,
    net::TcpListener,
    sync::{Arc,Mutex,atomic::{AtomicU8,AtomicUsize,Ordering}},
};
use tokio::task::JoinHandle;

struct Grant {
    nonce:String,
    challenge:String,
    mode:u8,
}
struct Idp {
    issuer:String,
    redirect:String,
    client:String,
    secret:Zeroizing<String>,
    key:EcdsaKeyPair,
    grants:Mutex<HashMap<String,Grant>>,
    mode:AtomicU8,
    discovery_redirect:AtomicU8,
    token_calls:AtomicUsize,
    trap_calls:AtomicUsize,
}
impl Idp {
    fn jwks(&self)->Value{
        let public=self.key.public_key().as_ref();
        assert_eq!(public.len(),65);
        json!({"keys":[{"kty":"EC","crv":"P-256","kid":"fixture-key","alg":"ES256",
            "use":"sig","key_ops":["verify"],"x":B64.encode(&public[1..33]),
            "y":B64.encode(&public[33..65])}]})
    }
}
async fn discovery(State(idp):State<Arc<Idp>>)->Response{
    if idp.discovery_redirect.load(Ordering::SeqCst)!=0{
        return Redirect::temporary(&format!("{}/trap",idp.issuer)).into_response();
    }
    Json(json!({
        "issuer":idp.issuer,"authorization_endpoint":format!("{}/authorize",idp.issuer),
        "token_endpoint":format!("{}/token",idp.issuer),"jwks_uri":format!("{}/jwks",idp.issuer),
        "response_types_supported":["code"],"grant_types_supported":["authorization_code"],
        "id_token_signing_alg_values_supported":["ES256"],
        "token_endpoint_auth_methods_supported":["client_secret_basic"],
        "code_challenge_methods_supported":["S256"]
    })).into_response()
}
async fn trap(State(idp):State<Arc<Idp>>)->StatusCode{
    idp.trap_calls.fetch_add(1,Ordering::SeqCst);
    StatusCode::BAD_REQUEST
}
async fn public_keys(State(idp):State<Arc<Idp>>)->Json<Value>{Json(idp.jwks())}
async fn authorize(State(idp):State<Arc<Idp>>,Query(q):Query<HashMap<String,String>>)->Response{
    let matches=|k:&str,v:&str|q.get(k).is_some_and(|s|s==v);
    if !matches("response_type","code")||!matches("client_id",&idp.client)||
       !matches("redirect_uri",&idp.redirect)||!matches("scope","openid")||
       !matches("code_challenge_method","S256"){
        return StatusCode::BAD_REQUEST.into_response();
    }
    let (Some(nonce),Some(challenge),Some(state))=(q.get("nonce"),q.get("code_challenge"),q.get("state"))else{
        return StatusCode::BAD_REQUEST.into_response();
    };
    if [nonce,challenge,state].iter().any(|s|s.len()!=43||B64.decode(s.as_str()).map_or(true,|v|v.len()!=32)){
        return StatusCode::BAD_REQUEST.into_response();
    }
    let code=random_token().unwrap();
    idp.grants.lock().unwrap().insert(code.clone(),Grant{
        nonce:nonce.clone(),challenge:challenge.clone(),mode:idp.mode.load(Ordering::SeqCst)
    });
    let mut redirect=Url::parse(&idp.redirect).unwrap();
    redirect.query_pairs_mut().append_pair("code",&code).append_pair("state",state);
    Redirect::to(redirect.as_str()).into_response()
}
async fn exchange(State(idp):State<Arc<Idp>>,headers:HeaderMap,Form(q):Form<HashMap<String,String>>)->Response{
    idp.token_calls.fetch_add(1,Ordering::SeqCst);
    let expected=Zeroizing::new(format!("Basic {}",STANDARD.encode(format!("{}:{}",
        form_component(&idp.client),form_component(&idp.secret)))));
    if !headers.get(header::AUTHORIZATION).and_then(|v|v.to_str().ok())
        .is_some_and(|s|same(s,&expected)){
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if q.get("grant_type").map(String::as_str)!=Some("authorization_code")||
       q.get("redirect_uri").map(String::as_str)!=Some(idp.redirect.as_str()){
        return StatusCode::BAD_REQUEST.into_response();
    }
    let (Some(code),Some(verifier))=(q.get("code"),q.get("code_verifier"))else{
        return StatusCode::BAD_REQUEST.into_response();
    };
    let grant=idp.grants.lock().unwrap().remove(code);
    let Some(grant)=grant else{return StatusCode::BAD_REQUEST.into_response();};
    if !same(&B64.encode(Sha256::digest(verifier.as_bytes())),&grant.challenge){
        return StatusCode::BAD_REQUEST.into_response();
    }
    let access=random_token().unwrap();
    let t=now().unwrap();
    let nonce=if grant.mode==1{random_token().unwrap()}else{grant.nonce};
    let subject=if grant.mode==2{"not-authorized"}else{"subject-1"};
    let head=json!({"alg":"ES256","kid":"fixture-key","typ":"JWT"});
    let claims=json!({"iss":idp.issuer,"sub":subject,"aud":idp.client,"azp":idp.client,
        "iat":t,"exp":t+100,"nonce":nonce,"at_hash":token_hash("ES256",&access).unwrap(),
        "c_hash":token_hash("ES256",code).unwrap()});
    let input=format!("{}.{}",B64.encode(serde_json::to_vec(&head).unwrap()),
        B64.encode(serde_json::to_vec(&claims).unwrap()));
    let signature=idp.key.sign(&SystemRandom::new(),input.as_bytes()).unwrap();
    let mut raw=signature.as_ref().to_vec();
    if grant.mode==3{raw[0]^=1;}
    let id_token=format!("{}.{}",input,B64.encode(raw));
    let access=if grant.mode==4{random_token().unwrap()}else{access};
    Json(json!({"id_token":id_token,"access_token":access,"token_type":"Bearer"})).into_response()
}

struct Running(JoinHandle<Result<(),std::io::Error>>);
impl Drop for Running{fn drop(&mut self){self.0.abort();}}
fn loopback()->(TcpListener,String){
    let listener=TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let origin=format!("https://{}",listener.local_addr().unwrap());
    (listener,origin)
}
fn serve(listener:TcpListener,tls:axum_server::tls_rustls::RustlsConfig,router:Router)->Running{
    let server=axum_server::from_tcp_rustls(listener,tls).unwrap();
    Running(tokio::spawn(async move{server.serve(router.into_make_service()).await}))
}
async fn ready(client:&reqwest::Client,origin:&str){
    for _ in 0..50{
        if client.get(format!("{origin}/healthz")).send().await.is_ok_and(|r|r.status()==StatusCode::OK){return;}
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("Loopback HTTPS fixture never reached readiness");
}
fn cookie(response:&reqwest::Response,name:&str)->String{
    for value in response.headers().get_all(header::SET_COOKIE).iter(){
        let value=value.to_str().unwrap();
        if value.starts_with(&format!("{name}=")){
            assert!(value.contains("; Secure")&&value.contains("; HttpOnly")&&value.contains("SameSite=Lax"),
                "auth cookie lacks secure attributes");
            return value.split(';').next().unwrap().to_owned();
        }
    }
    panic!("expected auth cookie absent");
}
fn location(response:&reqwest::Response)->String{
    response.headers().get(header::LOCATION).expect("missing redirect").to_str().unwrap().to_owned()
}
fn status(response:&reqwest::Response,expected:StatusCode){
    assert_eq!(response.status(),expected);
}
fn gate(request:reqwest::RequestBuilder,secret:&str)->reqwest::RequestBuilder{
    request.header("X-Multi-Backup-Private-Gate",secret)
}
async fn begin(browser:&reqwest::Client,origin:&str,idp:&str,private_gate:&str)->(String,String){
    let start=gate(browser.get(format!("{origin}/oidc/start")),private_gate).send().await.unwrap();
    status(&start,StatusCode::TEMPORARY_REDIRECT);
    let bind=cookie(&start,"mb_oidc_state");
    let authorize_url=location(&start);
    assert!(authorize_url.starts_with(&format!("{idp}/authorize?")));
    // Deliberately do not forward private gateway credentials to the IdP.
    let auth=browser.get(authorize_url).send().await.unwrap();
    status(&auth,StatusCode::SEE_OTHER);
    let callback=location(&auth);
    assert!(callback.starts_with(&format!("{origin}/oidc/callback?")));
    (bind,callback)
}
fn callback(browser:&reqwest::Client,url:&str,bind:&str,private_gate:&str)->reqwest::RequestBuilder{
    gate(browser.get(url),private_gate).header(header::COOKIE,bind)
}

#[tokio::test]
#[ignore = "run only via isolated HTTPS acceptance harness with ephemeral CA and private credentials"]
async fn live_https_idp_through_hardened_routes(){
    let root=PathBuf::from(env::var_os("MULTI_BACKUP_OIDC_TEST_FIXTURE_ROOT").expect("fixture root required"));
    let ca=fs::read(root.join("ca.pem")).unwrap();
    let secret_file=root.join("oidc-secret");
    let private_gate=read_secret(&root.join("gate")).unwrap();
    let recovery=read_secret(&root.join("recovery")).unwrap();
    let secret=read_secret(&secret_file).unwrap();
    let _=rustls::crypto::aws_lc_rs::default_provider().install_default();
    let tls=axum_server::tls_rustls::RustlsConfig::from_pem_file(root.join("leaf.pem"),root.join("leaf.key"))
        .await.unwrap();
    let (idp_listener,issuer)=loopback();
    let (app_listener,origin)=loopback();
    let redirect=format!("{origin}/oidc/callback");
    let cfg=OidcConfig{
        issuer:issuer.clone(),client_id:"fixture-client".into(),secret_file,redirect_uri:redirect.clone(),
        allowed_subjects:HashSet::from(["subject-1".into()]),fixture_ca:Some(ca.clone())
    };
    let idp=Arc::new(Idp{
        issuer:issuer.clone(),redirect,client:cfg.client_id.clone(),secret,
        key:EcdsaKeyPair::generate(&ECDSA_P256_SHA256_FIXED_SIGNING).unwrap(),
        grants:Mutex::new(HashMap::new()),mode:AtomicU8::new(0),discovery_redirect:AtomicU8::new(0),
        token_calls:AtomicUsize::new(0),trap_calls:AtomicUsize::new(0)
    });
    let idp_router=Router::new().route("/healthz",get(crate::health))
        .route("/.well-known/openid-configuration",get(discovery))
        .route("/authorize",get(authorize)).route("/token",post(exchange))
        .route("/jwks",get(public_keys)).route("/trap",get(trap)).with_state(idp.clone());
    let _idp_service=serve(idp_listener,tls.clone(),idp_router);
    let browser=OidcConfig::http_builder().no_proxy()
        .add_root_certificate(reqwest::Certificate::from_pem(&ca).unwrap()).build().unwrap();
    ready(&browser,&issuer).await;
    println!("OIDC_HTTPS_STAGE=IDENTITY_TLS_READY");
    // Untrusted CA must fail before discovery or code exchange.
    let mut untrusted=cfg.clone();untrusted.fixture_ca=None;
    assert!(untrusted.start().await.is_err());
    idp.discovery_redirect.store(1,Ordering::SeqCst);
    assert!(cfg.start().await.is_err());
    assert_eq!(idp.trap_calls.load(Ordering::SeqCst),0);
    idp.discovery_redirect.store(0,Ordering::SeqCst);
    println!("OIDC_HTTPS_STAGE=TRUST_AND_REDIRECT_DENIAL");

    // Keep actual security boundary, handlers and session state. Only TLS
    // transport/configuration and data are test-local.
    let store=root.join("store");let exports=root.join("exports");
    fs::create_dir(&store).unwrap();fs::create_dir(&exports).unwrap();
    let state=crate::AppState(Arc::new(crate::AppConfig{
        name:"ciadmin".into(),password_hash:String::new(),origin:origin.clone(),
        security:crate::security::SecurityPolicy::from_env(&origin).unwrap(),
        cloud_config:None,cloud_write_enabled:false,cloud_delete_enabled:false,cloud_recovery_enabled:false,
        root:store,expected_storage_id:None,identity:None,immutable_vault_root:None,s3_vault_config:None,
        exports,audit:root.join("audit.jsonl"),smtp:None,dav:None,ldap:None,oidc:Some(cfg),
        pending_oidc:Mutex::new(HashMap::new()),sessions:Mutex::new(HashMap::new()),
        failed_logins:Mutex::new(HashMap::new()),last_smtp_test:Mutex::new(None),cluster:None,agent_proxy_key:None,
    }));
    let app=Router::new().route("/healthz",get(crate::health))
        .route("/oidc/start",get(crate::oidc_start))
        .route("/oidc/callback",get(crate::oidc_callback))
        .route("/",get(crate::dashboard))
        .route("/api/backups",get(crate::backups))
        .route("/api/audit",get(crate::audit_list))
        .route("/api/export",post(crate::export))
        .route("/logout",post(crate::logout))
        .layer(axum::middleware::from_fn_with_state(state.clone(),crate::security::enforce_gateway))
        .with_state(state.clone());
    let _app_service=serve(app_listener,tls,app);
    ready(&browser,&origin).await;
    println!("OIDC_HTTPS_STAGE=APPLICATION_TLS_READY");
    status(&browser.get(format!("{origin}/oidc/start")).send().await.unwrap(),StatusCode::NOT_FOUND);
    let (bind,url)=begin(&browser,&origin,&issuer,&private_gate).await;
    status(&gate(browser.get(&url),&private_gate).send().await.unwrap(),StatusCode::UNAUTHORIZED);
    status(&callback(&browser,&url,"mb_oidc_state=invalid-state-1234567890",&private_gate)
        .send().await.unwrap(),StatusCode::UNAUTHORIZED);
    let before=idp.token_calls.load(Ordering::SeqCst);
    let (a,b)=tokio::join!(callback(&browser,&url,&bind,&private_gate).send(),
                          callback(&browser,&url,&bind,&private_gate).send());
    let (a,b)=(a.unwrap(),b.unwrap());
    let (success,denied)=if a.status()==StatusCode::SEE_OTHER{(a,b)}else{(b,a)};
    status(&success,StatusCode::SEE_OTHER);
    status(&denied,StatusCode::UNAUTHORIZED);
    assert_eq!(idp.token_calls.load(Ordering::SeqCst),before+1);
    println!("OIDC_HTTPS_STAGE=ATOMIC_LOCAL_REPLAY_DENIAL");
    let session=cookie(&success,"mb_session");
    assert!(success.headers().get_all(header::SET_COOKIE).iter().any(|v|v.to_str().unwrap()
        .starts_with("mb_oidc_state=;")&&v.to_str().unwrap().contains("Max-Age=0")));
    assert_eq!(location(&success),"/");
    let csrf={
        let sessions=state.0.sessions.lock().unwrap();
        assert_eq!(sessions.len(),1);
        let auth=sessions.get(session.split_once('=').unwrap().1).unwrap();
        assert_eq!(auth.user,"oidc:subject-1");
        auth.csrf.clone()
    };
    let get_app=|path:&str|gate(browser.get(format!("{origin}{path}")),&private_gate).header(header::COOKIE,session.as_str());
    status(&get_app("/").send().await.unwrap(),StatusCode::OK);
    let reader=get_app("/api/backups").send().await.unwrap();
    status(&reader,StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(serde_json::from_slice::<Value>(&reader.bytes().await.unwrap()).unwrap()["error"],"vault_not_configured");
    status(&get_app("/api/audit").send().await.unwrap(),StatusCode::FORBIDDEN);
    let destructive=gate(browser.post(format!("{origin}/api/export")),&private_gate)
        .header(header::COOKIE,session.as_str()).header(header::ORIGIN,origin.as_str())
        .header("X-CSRF-Token",csrf.as_str()).header("X-Multi-Backup-Recovery-Authorization",recovery.as_str())
        .header(header::CONTENT_TYPE,"application/json").body(json!({"backup_id":"unavailable"}).to_string()).send().await.unwrap();
    status(&destructive,StatusCode::FORBIDDEN);
    assert_eq!(serde_json::from_slice::<Value>(&destructive.bytes().await.unwrap()).unwrap()["error"],"recovery_approval_required");
    println!("OIDC_HTTPS_STAGE=READER_PRIVILEGES");
    let logged_out=gate(browser.post(format!("{origin}/logout")),&private_gate)
        .header(header::COOKIE,session.as_str()).header(header::ORIGIN,origin.as_str()).header("X-CSRF-Token",csrf.as_str())
        .send().await.unwrap();
    status(&logged_out,StatusCode::SEE_OTHER);
    status(&get_app("/").send().await.unwrap(),StatusCode::SEE_OTHER);
    println!("OIDC_HTTPS_STAGE=LOGOUT_REVOCATION");
    // Each signed response below is obtained via a real TLS token exchange.
    // Once denied, its pending state cannot be retried.
    for mode in [1,2,3,4]{
        idp.mode.store(mode,Ordering::SeqCst);
        let (bind,url)=begin(&browser,&origin,&issuer,&private_gate).await;
        let denied=callback(&browser,&url,&bind,&private_gate).send().await.unwrap();
        status(&denied,StatusCode::UNAUTHORIZED);
        assert!(denied.headers().get_all(header::SET_COOKIE).iter().all(|v|!v.to_str().unwrap().starts_with("mb_session=")));
        let count=idp.token_calls.load(Ordering::SeqCst);
        status(&callback(&browser,&url,&bind,&private_gate).send().await.unwrap(),StatusCode::UNAUTHORIZED);
        assert_eq!(idp.token_calls.load(Ordering::SeqCst),count);
    }
    assert!(state.0.sessions.lock().unwrap().is_empty());
    println!("OIDC_HTTPS_STAGE=SIGNED_NEGATIVE_CASES");
    let audit=fs::read_to_string(root.join("audit.jsonl")).unwrap();
    assert!(audit.contains("login_oidc_success")&&audit.contains("oidc_state_replay_rejected")
        &&audit.contains("oidc_token_validation_failed")&&audit.contains("recovery_approval_denied"));
    assert!(!audit.contains(private_gate.as_str())&&!audit.contains(recovery.as_str())
        &&!audit.contains(&session)&&!audit.contains(idp.secret.as_str()));
    println!("OIDC_HTTPS_ACCEPTANCE=PASS_SINGLE_NODE_HARDENED_ROUTES");
}
