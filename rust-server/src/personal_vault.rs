//! Write-only, owner-bound access-token vault. No token-return or use endpoint
//! exists yet. Scope labels and expiry are user-declared, not provider attestations.
use super::{AppState,session,same_origin,secure_headers,audit_actor};
use crate::cluster::Database;
use aes_gcm::{Aes256Gcm,KeyInit,Nonce,aead::{Aead,Payload}};
use axum::{extract::{State,Path,DefaultBodyLimit},http::{HeaderMap,StatusCode},
    response::Response,Json};
use serde::Deserialize;
use serde_json::{json,Value};
use rand::RngCore;
use std::{path::PathBuf,sync::Arc};
use zeroize::{Zeroize,Zeroizing};
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
const PROVIDERS:&[&str]=&["github","dropbox","google-drive","onedrive"];
#[derive(Clone)]
pub struct Vault(Arc<Zeroizing<Vec<u8>>>);
impl Vault{
    pub fn from_env()->Res<Option<Self>>{
        let Some(p)=std::env::var_os("MULTI_BACKUP_PERSONAL_VAULT_KEY_FILE")else{return Ok(None)};
        let bytes=Zeroizing::new(multi_backup_core::protected_config::read_owner_only(&PathBuf::from(p),128)?);
        let text=std::str::from_utf8(&bytes)?.trim();
        if text.len()!=64||!text.bytes().all(|b|b.is_ascii_hexdigit()){return Err("Expected separate 256-bit vault key in owner-only hex file".into())}
        let key=Zeroizing::new(hex::decode(text)?);
        Ok(Some(Self(Arc::new(key))))
    }
    fn seal(&self,owner:&str,provider:&str,id:&str,token:&str)->Res<(Vec<u8>,Vec<u8>)>{
        let cipher=Aes256Gcm::new_from_slice(self.0.as_slice()).map_err(|_|"Invalid vault key")?;
        let mut nonce=[0u8;12];rand::rngs::OsRng.fill_bytes(&mut nonce);
        let aad=serde_json::to_vec(&("multi-backup-personal-token-v1",owner,provider,id))?;
        let sealed=cipher.encrypt(Nonce::from_slice(&nonce),Payload{msg:token.as_bytes(),aad:&aad})
            .map_err(|_|"Token sealing failed")?;
        Ok((nonce.to_vec(),sealed))
    }
    #[cfg(test)]
    fn open(&self,owner:&str,provider:&str,id:&str,nonce:&[u8],sealed:&[u8])->Res<Zeroizing<Vec<u8>>>{
        if nonce.len()!=12{return Err("Invalid nonce".into())}
        let cipher=Aes256Gcm::new_from_slice(self.0.as_slice()).map_err(|_|"Invalid vault key")?;
        let aad=serde_json::to_vec(&("multi-backup-personal-token-v1",owner,provider,id))?;
        let token=cipher.decrypt(Nonce::from_slice(nonce),Payload{msg:sealed,aad:&aad})
            .map_err(|_|"Token authentication failed")?;
        Ok(Zeroizing::new(token))
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Enroll{
    provider:String,access_token:String,declared_scopes:Vec<String>,expires_hours:i32,
}
impl Drop for Enroll{fn drop(&mut self){self.access_token.zeroize();}}
fn enroll(db:&Database,vault:&Vault,actor:&str,req:&Enroll)->Res<String>{
    if !PROVIDERS.contains(&req.provider.as_str())||
      !super::plugin_access::personal_allowed(&req.provider,actor,actor)||
      req.access_token.is_empty()||req.access_token.len()>8192||
      req.access_token.chars().any(|c|c.is_control()||c.is_whitespace())||
      req.declared_scopes.is_empty()||req.declared_scopes.len()>32||
      req.declared_scopes.iter().any(|s|s.is_empty()||s.len()>128||s.chars().any(char::is_control))||
      !(1..=2160).contains(&req.expires_hours){
        return Err("Invalid scoped token enrollment".into())
    }
    let id=uuid::Uuid::new_v4().simple().to_string();
    let (nonce,sealed)=vault.seal(actor,&req.provider,&id,&req.access_token)?;
    db.connect()?.execute("INSERT INTO mb_personal_credentials
        (profile_id,owner_user,provider,declared_scopes,nonce,sealed,expires_at)
        VALUES($1,$2,$3,$4,$5,$6,now()+make_interval(hours=>$7))",
        &[&id,&actor,&req.provider,&req.declared_scopes,&nonce,&sealed,&req.expires_hours])?;
    Ok(id)
}
fn list(db:&Database,actor:&str)->Res<Value>{
    let rows=db.connect()?.query("SELECT profile_id,provider,declared_scopes,expires_at::text,
        expires_at>now() FROM mb_personal_credentials WHERE owner_user=$1
        ORDER BY created_at DESC LIMIT 101",&[&actor])?;
    Ok(json!({"profiles":rows.iter().take(100).map(|r|json!({
        "id":r.get::<_,String>(0),"provider":r.get::<_,String>(1),
        "declared_scopes":r.get::<_,Vec<String>>(2),"expires_at":r.get::<_,String>(3),
        "not_expired":r.get::<_,bool>(4),"provider_scope_verified":false,
        "execution_enabled":false})).collect::<Vec<_>>(),
        "truncated":rows.len()>100}))
}
fn revoke(db:&Database,actor:&str,id:&str)->Res<bool>{
    if id.len()!=32||!id.bytes().all(|b|b.is_ascii_hexdigit()){return Ok(false)}
    Ok(db.connect()?.execute("DELETE FROM mb_personal_credentials WHERE profile_id=$1 AND owner_user=$2",
        &[&id,&actor])?==1)
}
fn reply(status:StatusCode,v:Value)->Response{secure_headers((status,Json(v)))}
fn denied(status:StatusCode,msg:&str)->Response{reply(status,json!({"error":msg}))}
async fn context(state:&AppState,h:&HeaderMap,write:bool)->Result<(Database,Vault,String),Response>{
    let a=session(h,&state.0).await.ok_or_else(||denied(StatusCode::UNAUTHORIZED,"authentication_required"))?.1;
    if !state.0.security.hardened(){return Err(denied(StatusCode::FORBIDDEN,"hardened_https_required"))}
    if write&&(!same_origin(h,&state.0)||h.get("x-csrf-token").and_then(|v|v.to_str().ok())!=Some(a.csrf.as_str())){
        return Err(denied(StatusCode::FORBIDDEN,"csrf_rejected"))
    }
    let db=state.0.cluster.clone().ok_or_else(||denied(StatusCode::SERVICE_UNAVAILABLE,"personal_vault_disabled"))?;
    let vault=state.0.personal_vault.clone().ok_or_else(||denied(StatusCode::SERVICE_UNAVAILABLE,"personal_vault_disabled"))?;
    Ok((db,vault,a.user))
}
pub async fn profiles(State(s):State<AppState>,h:HeaderMap)->Response{
    let (db,_,actor)=match context(&s,&h,false).await{Ok(v)=>v,Err(e)=>return e};
    match tokio::task::spawn_blocking(move||list(&db,&actor)).await{
        Ok(Ok(v))=>reply(StatusCode::OK,v),_=>denied(StatusCode::SERVICE_UNAVAILABLE,"personal_vault_unavailable")
    }
}
pub async fn create(State(s):State<AppState>,h:HeaderMap,Json(req):Json<Enroll>)->Response{
    let (db,v,actor)=match context(&s,&h,true).await{Ok(v)=>v,Err(e)=>return e};
    let who=actor.clone();
    match tokio::task::spawn_blocking(move||enroll(&db,&v,&actor,&req)).await{
        Ok(Ok(id))=>{audit_actor(&s.0,"personal_token_enrolled",&who);reply(StatusCode::CREATED,json!({"id":id,"execution_enabled":false}))},
        _=>denied(StatusCode::BAD_REQUEST,"token_enrollment_rejected")
    }
}
pub async fn remove(State(s):State<AppState>,h:HeaderMap,Path(id):Path<String>)->Response{
    let (db,_,actor)=match context(&s,&h,true).await{Ok(v)=>v,Err(e)=>return e};
    let who=actor.clone();
    match tokio::task::spawn_blocking(move||revoke(&db,&actor,&id)).await{
        Ok(Ok(true))=>{audit_actor(&s.0,"personal_token_revoked_locally",&who);reply(StatusCode::OK,json!({"revoked_locally":true}))},
        _=>denied(StatusCode::NOT_FOUND,"profile_not_found")
    }
}
pub fn body_limit()->DefaultBodyLimit{DefaultBodyLimit::max(32*1024)}
#[cfg(test)]
mod tests{
    use super::*;
    fn vault()->Vault{Vault(Arc::new(Zeroizing::new(vec![37;32])))}
    #[test]fn owner_provider_id_and_ciphertext_are_authenticated(){
        let v=vault();
        let (n,mut c)=v.seal("oidc:alice","github","x","token-fixture").unwrap();
        assert_eq!(&*v.open("oidc:alice","github","x",&n,&c).unwrap(),b"token-fixture");
        assert!(v.open("admin","github","x",&n,&c).is_err());
        assert!(v.open("oidc:alice","dropbox","x",&n,&c).is_err());
        assert!(v.open("oidc:alice","github","y",&n,&c).is_err());
        c[0]^=1;assert!(v.open("oidc:alice","github","x",&n,&c).is_err());
    }
    #[test]
    #[ignore="requires disposable genuine PostgreSQL 16"]
    fn real_pg_personal_credentials_are_encrypted_and_owner_only(){
        let db=crate::cluster::live_pg_ci_fixture();let v=vault();
        let actor=format!("oidc:{}",uuid::Uuid::new_v4().simple());
        let token=format!("fixture-{}",uuid::Uuid::new_v4().simple());
        let id=enroll(&db,&v,&actor,&Enroll{provider:"github".into(),access_token:token.clone(),
            declared_scopes:vec!["contents:read".into()],expires_hours:1}).unwrap();
        let r=db.connect().unwrap().query_one("SELECT nonce,sealed FROM mb_personal_credentials WHERE profile_id=$1",&[&id]).unwrap();
        let n:Vec<u8>=r.get(0);let c:Vec<u8>=r.get(1);
        assert!(!c.windows(token.len()).any(|x|x==token.as_bytes()));
        assert_eq!(v.open(&actor,"github",&id,&n,&c).unwrap().as_slice(),token.as_bytes());
        assert!(v.open("admin","github",&id,&n,&c).is_err());
        let own=list(&db,&actor).unwrap();assert_eq!(own["profiles"][0]["id"],id);
        assert!(!own.to_string().contains(&token));
        assert_eq!(list(&db,"admin").unwrap()["profiles"].as_array().unwrap().len(),0);
        assert!(!revoke(&db,"admin",&id).unwrap());assert!(revoke(&db,&actor,&id).unwrap());
    }
}
