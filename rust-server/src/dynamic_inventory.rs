//! Signed discovery and opt-in local administrator-provisioned tasks.
//! No arbitrary browser-provided payload, per-user credential delegation,
//! cluster execution or production readiness claim.
use super::{AppState,session,same_origin,audit_actor,secure_headers};
use axum::{extract::{State,Path},http::{HeaderMap,StatusCode},response::Response,Json};
use multi_backup_core::dynamic_plugins::Registry;
use serde_json::json;
use std::{path::{Path as FsPath,PathBuf},sync::OnceLock,time::Duration,collections::BTreeMap};
use serde::Deserialize;
use sha2::{Digest,Sha256};
use zeroize::Zeroizing;
use multi_backup_core::{dynamic_task::{Role,MAX_REQUEST},protected_config::read_owner_only};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
struct TaskService{config:PathBuf,host:PathBuf,slots:tokio::sync::Semaphore}
static TASKS:OnceLock<TaskService>=OnceLock::new();
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskFile{schema:u32,tasks:BTreeMap<String,Task>}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Task{plugin:String,role:String,digest:String,request:PathBuf,request_sha256:String,timeout_seconds:u64}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Confirmation{confirm:String}
fn token(s:&str)->bool{!s.is_empty()&&s.len()<=80&&s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'-')}
fn digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn canonical_file(p:&FsPath)->bool{
    p.is_absolute()&&p.canonicalize().is_ok_and(|v|v==p)&&std::fs::symlink_metadata(p).is_ok_and(|m|m.is_file())
}
impl Task{
    fn valid(&self)->bool{
        token(&self.plugin)&&Role::parse(&self.role).is_some()&&digest(&self.digest)&&
        digest(&self.request_sha256)&&self.request.is_absolute()&&(1..=1800).contains(&self.timeout_seconds)
    }
    // Bind confirmation to all executable inputs, including path and deadline.
    // The operator sees only this opaque revision, never the request SHA/path.
    fn revision(&self,id:&str)->String{
        let mut h=Sha256::new();
        for v in [id.as_bytes(),self.plugin.as_bytes(),self.role.as_bytes(),self.digest.as_bytes(),
            self.request.as_os_str().as_encoded_bytes(),self.request_sha256.as_bytes()]{
            h.update((v.len() as u64).to_be_bytes());h.update(v);
        }
        h.update(self.timeout_seconds.to_be_bytes());hex::encode(h.finalize())
    }
    fn request_bytes(&self)->Result<Zeroizing<Vec<u8>>>{
        if !canonical_file(&self.request){return Err("Invalid private task request".into());}
        let bytes=Zeroizing::new(read_owner_only(&self.request,MAX_REQUEST as u64)?);
        if hex::encode(Sha256::digest(&*bytes))!=self.request_sha256{return Err("Task request pin mismatch".into());}
        Ok(bytes)
    }
}
fn load_tasks(path:&FsPath)->Result<TaskFile>{
    if !canonical_file(path){return Err("Invalid task configuration path".into());}
    let bytes=Zeroizing::new(read_owner_only(path,128*1024)?);
    let tasks:TaskFile=serde_json::from_slice(&bytes)?;
    if tasks.schema!=1||tasks.tasks.len()>64||tasks.tasks.iter().any(|(id,t)|!token(id)||!t.valid()){
        return Err("Invalid local task allowlist".into());
    }
    Ok(tasks)
}
fn configure_tasks(clustered:bool)->Result<()>{
    match (std::env::var_os("MULTI_BACKUP_DYNAMIC_TASKS"),std::env::var_os("MULTI_BACKUP_PLUGIN_HOST")){
        (None,None)=>Ok(()),
        (Some(config),Some(host))=>{
            if clustered||!cfg!(target_os="linux")||REGISTRY.get().is_none(){
                return Err("Local dynamic tasks require standalone Linux and signed module discovery".into());
            }
            let config=PathBuf::from(config);let host=PathBuf::from(host);
            if !canonical_file(&host){return Err("Canonical provisioned plugin host required".into());}
            load_tasks(&config)?;
            TASKS.set(TaskService{config,host,slots:tokio::sync::Semaphore::new(1)})
                .map_err(|_|"Local task service already configured")?;
            Ok(())
        },
        _=>Err("Both local task allowlist and plugin host must be configured".into())
    }
}
fn public_tasks(tasks:&TaskFile)->serde_json::Value{
    json!(tasks.tasks.iter().map(|(id,t)|json!({"id":id,"plugin":t.plugin,"role":t.role,
        "digest":t.digest,"revision":t.revision(id)})).collect::<Vec<_>>())
}
static REGISTRY:OnceLock<Registry>=OnceLock::new();
pub async fn start(clustered:bool)->Result<()>{
    match (std::env::var_os("MULTI_BACKUP_PLUGIN_DIR"),std::env::var_os("MULTI_BACKUP_PLUGIN_POLICY")){
        (None,None)=>return configure_tasks(clustered),
        (Some(root),Some(policy))=>{
            let registry=Registry::new(PathBuf::from(root),PathBuf::from(policy))?;
            REGISTRY.set(registry).map_err(|_|"Plugin registry already configured")?;
        },
        _=>return Err("Plugin discovery needs both directory and policy".into())
    }
    let registry=REGISTRY.get().ok_or("Plugin registry missing")?;
    tokio::task::spawn_blocking(move||registry.rescan()).await??;
    configure_tasks(clustered)?;
    tokio::spawn(async move{
        let mut interval=tokio::time::interval(Duration::from_secs(60));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        interval.tick().await;
        loop{
            interval.tick().await;
            if !matches!(tokio::task::spawn_blocking(move||registry.rescan()).await,Ok(Ok(_))){
                eprintln!("Plugin discovery failed; verified inventory cleared");
            }
        }
    });
    Ok(())
}
pub async fn inventory(State(state):State<AppState>,headers:HeaderMap)->Response{
    let Some((_,actor))=session(&headers,&state.0).await else{return secure_headers(StatusCode::UNAUTHORIZED)};
    if actor.user!=state.0.name{return secure_headers(StatusCode::FORBIDDEN);}
    let Some(registry)=REGISTRY.get() else{
        return secure_headers(Json(json!({"enabled":false,"execution_enabled":false,"modules":{}})));
    };
    match registry.snapshot(){
        Ok(value)=>secure_headers(Json(json!({"enabled":true,"execution_enabled":TASKS.get().is_some(),
            "modules":value.modules,"rejected":value.rejected,"scope":if TASKS.get().is_some(){"standalone_admin_pinned_tasks"}else{"verified_discovery_only"}}))),
        Err(_)=>secure_headers(StatusCode::SERVICE_UNAVAILABLE)
    }
}
pub async fn rescan(State(state):State<AppState>,headers:HeaderMap)->Response{
    let Some((_,actor))=session(&headers,&state.0).await else{return secure_headers(StatusCode::UNAUTHORIZED)};
    if actor.user!=state.0.name||!same_origin(&headers,&state.0)||
        headers.get("x-csrf-token").and_then(|h|h.to_str().ok())!=Some(actor.csrf.as_str()){
        return secure_headers(StatusCode::FORBIDDEN);
    }
    let Some(registry)=REGISTRY.get() else{return secure_headers(StatusCode::SERVICE_UNAVAILABLE)};
    match tokio::task::spawn_blocking(move||registry.rescan()).await{
        Ok(Ok(value))=>{
            audit_actor(&state.0,"external_plugin_inventory_rescanned",&actor.user);
            secure_headers(Json(json!({"enabled":true,"execution_enabled":TASKS.get().is_some(),
                "modules":value.modules,"rejected":value.rejected,"scope":if TASKS.get().is_some(){"standalone_admin_pinned_tasks"}else{"verified_discovery_only"}})))
        },
        _=>secure_headers(StatusCode::SERVICE_UNAVAILABLE)
    }
}

pub async fn tasks(State(state):State<AppState>,headers:HeaderMap)->Response{
    let Some((_,actor))=session(&headers,&state.0).await else{return secure_headers(StatusCode::UNAUTHORIZED)};
    if actor.user!=state.0.name{return secure_headers(StatusCode::FORBIDDEN);}
    let Some(service)=TASKS.get() else{return secure_headers(Json(json!({"enabled":false,"tasks":[]})))};
    match tokio::task::spawn_blocking(move||load_tasks(&service.config)).await{
        Ok(Ok(value))=>secure_headers(Json(json!({"enabled":true,"tasks":public_tasks(&value)}))),
        _=>secure_headers(StatusCode::SERVICE_UNAVAILABLE)
    }
}
fn run_task(service:&TaskService,registry:&Registry,id:&str,confirmation:&str)->Result<serde_json::Value>{
    if !token(id)||!canonical_file(&service.host){return Err("Invalid configured task".into());}
    let file=load_tasks(&service.config)?;
    let t=file.tasks.get(id).ok_or("Task not provisioned")?;
    if confirmation!=format!("RUN:{id}:{}",t.revision(id)){return Err("Task revision confirmation mismatch".into());}
    let request=t.request_bytes()?;
    registry.execute_pinned(&t.plugin,Role::parse(&t.role).ok_or("Invalid role")?,&service.host,
        &request,Duration::from_secs(t.timeout_seconds),&t.digest)
}
pub async fn run(State(state):State<AppState>,headers:HeaderMap,Path(id):Path<String>,Json(body):Json<Confirmation>)->Response{
    let Some((_,actor))=session(&headers,&state.0).await else{return secure_headers(StatusCode::UNAUTHORIZED)};
    if actor.user!=state.0.name||!same_origin(&headers,&state.0)||
        headers.get("x-csrf-token").and_then(|h|h.to_str().ok())!=Some(actor.csrf.as_str()){
        return secure_headers(StatusCode::FORBIDDEN);
    }
    // The local task may perform a restore or another privileged provider
    // operation. Preserve the existing independent recovery authorization.
    if !state.0.security.recovery_ok(&headers){
        audit_actor(&state.0,"external_plugin_task_approval_denied",&actor.user);
        return secure_headers(StatusCode::FORBIDDEN);
    }
    if !token(&id)||body.confirm.len()>160{return secure_headers(StatusCode::BAD_REQUEST);}
    let (Some(service),Some(registry))=(TASKS.get(),REGISTRY.get()) else{return secure_headers(StatusCode::SERVICE_UNAVAILABLE)};
    let Ok(permit)=service.slots.try_acquire() else{return secure_headers(StatusCode::CONFLICT)};
    // Keep permit and audit completion in the blocking task even if the
    // browser disconnects. Never include request/receipt/error in audit.
    audit_actor(&state.0,"external_plugin_task_requested",&actor.user);
    let result=tokio::task::spawn_blocking(move||{
        let _permit=permit;
        let result=run_task(service,registry,&id,&body.confirm);
        audit_actor(&state.0,if result.is_ok(){"external_plugin_task_succeeded"}else{"external_plugin_task_failed"},&actor.user);
        result
    }).await;
    match result{
        Ok(Ok(receipt))=>secure_headers(Json(json!({"completed":true,"receipt":receipt}))),
        _=>secure_headers(StatusCode::UNPROCESSABLE_ENTITY)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn task_config_pins_private_request_and_exposes_no_paths(){
        let dir=tempfile::tempdir().unwrap();
        let request=dir.path().join("private-request.json");let config=dir.path().join("tasks.json");
        let body=b"{\"secret_fixture\":\"not-public\"}";
        std::fs::write(&request,body).unwrap();
        let mut value=json!({"schema":1,"tasks":{"test":{"plugin":"sqlite","role":"b-in","digest":"a".repeat(64),
            "request":request,"request_sha256":hex::encode(Sha256::digest(body)),"timeout_seconds":10}}});
        let write=|v:&serde_json::Value|{std::fs::write(&config,serde_json::to_vec(v).unwrap()).unwrap();
            #[cfg(unix)]{use std::os::unix::fs::PermissionsExt;std::fs::set_permissions(&config,std::fs::Permissions::from_mode(0o600)).unwrap();}};
        #[cfg(unix)]{use std::os::unix::fs::PermissionsExt;std::fs::set_permissions(&request,std::fs::Permissions::from_mode(0o600)).unwrap();}
        write(&value);let file=load_tasks(&config).unwrap();let task=&file.tasks["test"];
        assert_eq!(&*task.request_bytes().unwrap(),body);
        let public=public_tasks(&file).to_string();
        assert!(!public.contains("private-request")&&!public.contains("not-public")&&!public.contains(&task.request_sha256));
        let rev=task.revision("test");value["tasks"]["test"]["timeout_seconds"]=json!(11);write(&value);
        assert_ne!(load_tasks(&config).unwrap().tasks["test"].revision("test"),rev);
        std::fs::write(&request,b"tamper").unwrap();assert!(task.request_bytes().is_err());
        value["tasks"]["test"]["role"]=json!("admin");write(&value);assert!(load_tasks(&config).is_err());
        assert!(!token("../test")&&!token("a/b")&&!token(""));
    }
}
