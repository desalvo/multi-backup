//! Signed discovery and opt-in local administrator-provisioned tasks.
//! No arbitrary browser-provided payload, per-user credential delegation,
//! cluster execution or production readiness claim.
use super::{AppState,session,same_origin,audit_actor,secure_headers};
use axum::{extract::{State,Path},http::{HeaderMap,StatusCode},response::Response,Json};
use multi_backup_core::dynamic_plugins::{Registry,local_isolated_write};
use serde_json::json;
use std::{path::{Path as FsPath,PathBuf},sync::{OnceLock,Mutex},time::{Duration,Instant},collections::BTreeMap};
use serde::Deserialize;
use sha2::{Digest,Sha256};
use zeroize::Zeroizing;
use multi_backup_core::{dynamic_task::{Role,MAX_REQUEST},protected_config::read_owner_only};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
struct TaskService{config:PathBuf,host:PathBuf,journal:PathBuf,slots:tokio::sync::Semaphore}
static TASKS:OnceLock<TaskService>=OnceLock::new();
struct Running { invocation:String,task:String,started:Instant,timeout:u64,estimate:Option<u64>,telemetry:multi_backup_core::task_progress::Shared }
static RUNNING:Mutex<Option<Running>>=Mutex::new(None);
struct RunningGuard;
impl Drop for RunningGuard{fn drop(&mut self){if let Ok(mut r)=RUNNING.lock(){*r=None;}}}
fn estimated_duration(mut samples:Vec<u64>)->Option<u64>{
    samples.retain(|v|*v>0);samples.sort_unstable();
    samples.get(samples.len()/2).copied()
}
fn progress(elapsed:u64,estimate:Option<u64>,timeout:u64)->serde_json::Value{
    // Historical duration is not measured work. Never synthesize a percent
    // or a zero ETA after the estimate was exceeded.
    let remaining=estimate.filter(|v|*v>elapsed).map(|v|v-elapsed);
    let estimated_percent=estimate.filter(|v|*v>elapsed&&*v>0).map(|v|((elapsed as u128*100/v as u128).min(99)) as u64);
    json!({"elapsed_seconds":elapsed,"eta_seconds":remaining,"eta_basis":if remaining.is_some(){"historical_same_revision"}else{"unavailable"},
        "progress_percent":null,"estimated_percent":estimated_percent,"timeout_seconds":timeout,"timeout_remaining_seconds":timeout.saturating_sub(elapsed)})
}
fn previous_duration(root:&FsPath,task:&str,revision:&str)->Option<u64>{
    let mut samples=Vec::new();
    for entry in std::fs::read_dir(root).ok()?.take(MAX_RECORDS*2).flatten(){
        let name=entry.file_name();let Some(name)=name.to_str() else{continue};
        let Some(id)=name.strip_suffix(".start").filter(|v|invocation(v)) else{continue};
        let Ok(raw)=read_owner_only(&entry.path(),4096) else{continue};
        let Ok(start)=serde_json::from_slice::<serde_json::Value>(&raw) else{continue};
        if start["task"]!=task||start["revision"]!=revision||start["invocation"]!=id{continue;}
        let Ok(raw)=read_owner_only(&root.join(format!("{id}.finish")),4096) else{continue};
        let Ok(finish)=serde_json::from_slice::<serde_json::Value>(&raw) else{continue};
        if finish["invocation"]==id&&finish["state"]=="completed"{
            if let Some(v)=finish["duration_seconds"].as_u64().filter(|v|*v<=86400){samples.push(v);}
        }
    }
    estimated_duration(samples)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskFile{schema:u32,tasks:BTreeMap<String,Task>}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Task{plugin:String,role:String,digest:String,request:PathBuf,request_sha256:String,timeout_seconds:u64,#[serde(default)]browse_pagination:bool,#[serde(default)]browse_parent:Option<BrowseLink>}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BrowseLink{task:String,folder:String}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Confirmation{confirm:String,#[serde(default)]page:Option<BrowsePage>}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BrowsePage{offset:u32,#[serde(default)]snapshot_sha256:Option<String>}
fn token(s:&str)->bool{!s.is_empty()&&s.len()<=80&&s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'-')}
fn digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn canonical_file(p:&FsPath)->bool{
    p.is_absolute()&&p.canonicalize().is_ok_and(|v|v==p)&&std::fs::symlink_metadata(p).is_ok_and(|m|m.is_file())
}
impl Task{
    fn valid(&self)->bool{
        token(&self.plugin)&&Role::parse(&self.role).is_some()&&digest(&self.digest)&&
        digest(&self.request_sha256)&&self.request.is_absolute()&&(1..=1800).contains(&self.timeout_seconds)&&
        (!self.browse_pagination||(self.role=="b-in"&&matches!(self.plugin.as_str(),"google-drive"|"onedrive"|"dropbox"|"box"|"icloud")))&&
        self.browse_parent.as_ref().is_none_or(|p|self.browse_pagination&&token(&p.task)&&folder_key(&p.folder))
    }
    fn execution_blocked_reason(&self)->Option<&'static str>{
        if Role::parse(&self.role).is_some_and(|role|local_isolated_write(&self.plugin,role)){
            Some("isolated_local_write_only")
        }else{None}
    }
    // Bind confirmation to all executable inputs, including path and deadline.
    // The operator sees only this opaque revision, never the request SHA/path.
    fn revision(&self,id:&str)->String{
        let mut h=Sha256::new();
        for v in [id.as_bytes(),self.plugin.as_bytes(),self.role.as_bytes(),self.digest.as_bytes(),
            self.request.as_os_str().as_encoded_bytes(),self.request_sha256.as_bytes()]{
            h.update((v.len() as u64).to_be_bytes());h.update(v);
        }
        h.update(self.timeout_seconds.to_be_bytes());
        if self.browse_pagination{h.update(b"browse-pagination-v1");}
        if let Some(p)=&self.browse_parent{
            h.update(b"browse-parent-v1");
            for v in [p.task.as_bytes(),p.folder.as_bytes()]{h.update((v.len() as u64).to_be_bytes());h.update(v);}
        }
        hex::encode(h.finalize())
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
    validate_browse_graph(&tasks)?;
    Ok(tasks)
}

const MAX_RECORDS:usize=4096;
fn invocation(s:&str)->bool{s.len()==32&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn private_journal(path:&FsPath,config:&FsPath)->Result<()>{
    if !path.is_absolute()||path.canonicalize()?!=path{return Err("Canonical private task journal required".into());}
    let m=std::fs::symlink_metadata(path)?;
    if !m.is_dir(){return Err("Task journal must be an ordinary directory".into());}
    #[cfg(unix)]{
        use std::os::unix::fs::MetadataExt;
        // load_tasks checks that the config is owned by the effective UID.
        if m.mode()&0o077!=0||m.uid()!=std::fs::metadata(config)?.uid(){return Err("Owner-private task journal required".into());}
    }
    Ok(())
}
fn journal_write(root:&FsPath,name:&str,value:&serde_json::Value)->Result<()>{
    use std::io::Write;
    let mut options=std::fs::OpenOptions::new();options.create_new(true).write(true);
    #[cfg(unix)]{use std::os::unix::fs::OpenOptionsExt;options.mode(0o600);}
    let mut f=options.open(root.join(name))?;
    serde_json::to_writer(&mut f,value)?;f.write_all(b"\n")?;f.sync_all()?;
    std::fs::File::open(root)?.sync_all()?;Ok(())
}
fn journal_begin(root:&FsPath,id:&str,task:&str,revision:&str)->Result<()>{
    if !invocation(id)||!token(task){return Err("Invalid task invocation".into());}
    // Bounded metadata only. Never delete or replay a prior invocation.
    if std::fs::read_dir(root)?.take(MAX_RECORDS*2).count()>=MAX_RECORDS*2{
        return Err("Task journal full; archive after reconciliation".into());
    }
    journal_write(root,&format!("{id}.start"),&json!({"invocation":id,"task":task,"revision":revision,"state":"unresolved",
        "started":multi_backup_core::utc_time::rfc3339_auto(multi_backup_core::utc_time::now())}))
}
fn journal_finish(root:&FsPath,id:&str,success:bool,duration:u64)->Result<()>{
    if !invocation(id){return Err("Invalid task invocation".into());}
    journal_write(root,&format!("{id}.finish"),&json!({"invocation":id,
        "state":if success{"completed"}else{"failed_requires_reconciliation"},"duration_seconds":duration,
        "finished":multi_backup_core::utc_time::rfc3339_auto(multi_backup_core::utc_time::now())}))
}
fn journal_status(root:&FsPath,id:&str)->Result<serde_json::Value>{
    if !invocation(id){return Err("Invalid task invocation".into());}
    let start:serde_json::Value=serde_json::from_slice(&read_owner_only(&root.join(format!("{id}.start")),4096)?)?;
    if start["invocation"]!=id||start["state"]!="unresolved"{return Err("Invalid journal start".into());}
    let mut result=json!({"invocation":id,"task":start["task"],"started":start["started"],"state":"unresolved"});
    // Missing or incomplete terminal file is deliberately unresolved, not
    // safe to retry. A crash can happen after external publication.
    if let Ok(bytes)=read_owner_only(&root.join(format!("{id}.finish")),4096){
        if let Ok(finish)=serde_json::from_slice::<serde_json::Value>(&bytes){
            if finish["invocation"]==id&&matches!(finish["state"].as_str(),Some("completed"|"failed_requires_reconciliation")){
                result["state"]=finish["state"].clone();result["finished"]=finish["finished"].clone();
                result["elapsed_seconds"]=finish["duration_seconds"].clone();
                result["progress_percent"]=if finish["state"]=="completed"{json!(100)}else{serde_json::Value::Null};
            }
        }
    }
    Ok(result)
}
fn configure_tasks(clustered:bool)->Result<()>{
    match (std::env::var_os("MULTI_BACKUP_DYNAMIC_TASKS"),std::env::var_os("MULTI_BACKUP_PLUGIN_HOST"),std::env::var_os("MULTI_BACKUP_DYNAMIC_JOURNAL")){
        (None,None,None)=>Ok(()),
        (Some(config),Some(host),Some(journal))=>{
            if clustered||!cfg!(target_os="linux")||REGISTRY.get().is_none(){
                return Err("Local dynamic tasks require standalone Linux and signed module discovery".into());
            }
            let config=PathBuf::from(config);let host=PathBuf::from(host);
            if !canonical_file(&host){return Err("Canonical provisioned plugin host required".into());}
            load_tasks(&config)?;
            let journal=PathBuf::from(journal);private_journal(&journal,&config)?;
            TASKS.set(TaskService{config,host,journal,slots:tokio::sync::Semaphore::new(1)})
                .map_err(|_|"Local task service already configured")?;
            Ok(())
        },
        _=>Err("Local task allowlist, plugin host and private journal must all be configured".into())
    }
}
fn public_tasks(tasks:&TaskFile)->serde_json::Value{
    let active=RUNNING.lock().ok().and_then(|r|r.as_ref().map(|v|(v.task.clone(),v.invocation.clone())));
    json!(tasks.tasks.iter().map(|(id,t)|json!({"id":id,"plugin":t.plugin,"role":t.role,
        "digest":t.digest,"revision":t.revision(id),"timeout_seconds":t.timeout_seconds,"browse_pagination":t.browse_pagination,
        "browse_parent":t.browse_parent.as_ref().map(|p|json!({"task":p.task,"folder":p.folder})),
        "execution_blocked_reason":t.execution_blocked_reason(),
        "active_invocation":active.as_ref().filter(|(task,_)|task==id).map(|(_,invocation)|invocation)})).collect::<Vec<_>>())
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
// A syntactically valid but unprovisioned or stale confirmation is a
// semantic admission rejection (422), not malformed HTTP input (400).
fn confirmed_task<'a>(file:&'a TaskFile,id:&str,confirmation:&str)->std::result::Result<(&'a Task,String),StatusCode>{
    let t=file.tasks.get(id).ok_or(StatusCode::UNPROCESSABLE_ENTITY)?;
    let revision=t.revision(id);
    if confirmation!=format!("RUN:{id}:{revision}"){return Err(StatusCode::UNPROCESSABLE_ENTITY);}
    Ok((t,revision))
}
// The only browser-derived request fields are a bounded page offset and
// metadata digest. They cannot select a provider, credential, path, operation,
// role, target or timeout. All executable authority remains operator-pinned.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BrowseBase{operation:String,profile:PathBuf,limit:u32,confirm:String}
// An explorer link is presentation metadata, never an authorization grant.
fn folder_key(s:&str)->bool{
    !s.is_empty()&&s.len()<=256&&s!="."&&s!=".."&&!s.contains('/')&&!s.contains('\\')&&!s.chars().any(char::is_control)
}
fn scope_of(task:&Task,raw:&[u8])->Result<(String,String)>{
    let base:BrowseBase=serde_json::from_slice(raw)?;
    if !task.browse_pagination||base.operation!="cloud-folder-browse-v1"||!base.profile.is_absolute()||
        !(1..=40).contains(&base.limit)||base.confirm.len()>2048{return Err("Invalid browse scope template".into());}
    if task.plugin=="icloud"{
        let (config,parent)=base.confirm.strip_prefix("BROWSE-ICLOUD:").and_then(|v|v.split_once(':')).ok_or("Missing iCloud scope")?;
        if !digest(config)||!parent.starts_with("icloud:"){return Err("Invalid iCloud scope".into());}
        return Ok((config.into(),parent.into()));
    }
    let prefix=format!("BROWSE-CLOUD:{}:",task.plugin);
    let rest=base.confirm.strip_prefix(prefix.as_str()).ok_or("Missing exact native browse scope")?;
    let (authority,parent)=if task.plugin=="onedrive"{
        let (account,rest)=rest.split_once(':').ok_or("Missing Graph account")?;
        let (drive,folder)=rest.split_once(':').ok_or("Missing Graph drive")?;
        if account.is_empty()||drive.is_empty()||folder.contains(':'){return Err("Invalid Graph browse scope".into());}
        (format!("{account}:{drive}"),folder)
    }else{
        let (account,folder)=rest.split_once(":-:").ok_or("Missing native folder separator")?;
        if account.is_empty(){return Err("Missing browse account".into());}
        (account.into(),folder)
    };
    if !folder_key(parent){return Err("Invalid exact folder key".into());}
    Ok((authority,parent.into()))
}
fn linked_scope_matches(plugin:&str,parent:&(String,String),child:&(String,String),key:&str)->bool{
    if parent.0!=child.0||!folder_key(key){return false;}
    if plugin=="icloud"{
        if key.contains(':'){return false;}
        let expected=if parent.1.ends_with(':'){format!("{}{key}",parent.1)}
            else{format!("{}/{key}",parent.1.trim_end_matches('/'))};
        child.1==expected
    }else{child.1==key&&parent.1!=child.1}
}
fn validate_browse_graph(file:&TaskFile)->Result<()>{
    let mut links=std::collections::BTreeSet::new();
    for (id,task) in &file.tasks{
        let Some(link)=&task.browse_parent else{continue};
        let parent=file.tasks.get(&link.task).ok_or("Unknown browse parent task")?;
        if !task.valid()||!parent.valid()||!parent.browse_pagination||parent.plugin!=task.plugin||id==&link.task||
            !links.insert((link.task.as_str(),link.folder.as_str())){
            return Err("Invalid or ambiguous browse task link".into());
        }
        let mut seen=std::collections::BTreeSet::new();
        let mut cursor=id.as_str();
        loop{
            if !seen.insert(cursor){return Err("Cyclic browse task graph".into());}
            let node=file.tasks.get(cursor).ok_or("Unknown browse ancestor")?;
            match &node.browse_parent{Some(p)=>cursor=&p.task,None=>break}
        }
        let p=scope_of(parent,&parent.request_bytes()?)?;
        let c=scope_of(task,&task.request_bytes()?)?;
        if !linked_scope_matches(&task.plugin,&p,&c,&link.folder){
            return Err("Browse link scope differs from pinned task templates".into());
        }
    }
    Ok(())
}
fn browse_request(task:&Task,raw:&[u8],page:Option<&BrowsePage>)->Result<Zeroizing<Vec<u8>>>{
    if !task.browse_pagination{
        if page.is_some(){return Err("Pagination not provisioned".into());}
        return Ok(Zeroizing::new(raw.to_vec()));
    }
    if !task.valid(){return Err("Invalid browse task role/provider".into());}
    let base:BrowseBase=serde_json::from_slice(raw)?;
    if base.operation!="cloud-folder-browse-v1"||!base.profile.is_absolute()||!(1..=40).contains(&base.limit)||base.confirm.is_empty()||base.confirm.len()>2048{
        return Err("Invalid operator-pinned browse template".into());
    }
    let (offset,pin)=page.map(|p|(p.offset,p.snapshot_sha256.as_deref())).unwrap_or((0,None));
    if offset>4096||(offset>0&&pin.is_none())||pin.is_some_and(|p|!digest(p)){
        return Err("Invalid browse page or snapshot pin".into());
    }
    let mut body=json!({"operation":base.operation,"profile":base.profile,"limit":base.limit,"confirm":base.confirm,"offset":offset});
    if let Some(pin)=pin{body["snapshot_sha256"]=json!(pin);}
    let bytes=Zeroizing::new(serde_json::to_vec(&body)?);
    if bytes.len()>MAX_REQUEST{return Err("Derived browse request exceeds worker bound".into());}Ok(bytes)
}
fn run_task(service:&TaskService,registry:&Registry,t:&Task,request:&[u8])->Result<serde_json::Value>{
    if !canonical_file(&service.host){return Err("Invalid configured task host".into());}
    registry.execute_pinned(&t.plugin,Role::parse(&t.role).ok_or("Invalid role")?,&service.host,
        request,Duration::from_secs(t.timeout_seconds),&t.digest)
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
    let Some(job)=headers.get("x-mb-invocation").and_then(|h|h.to_str().ok()).filter(|v|invocation(v)).map(str::to_owned)
        else{return secure_headers(StatusCode::BAD_REQUEST)};
    if !token(&id)||body.confirm.len()>160{return secure_headers(StatusCode::BAD_REQUEST);}
    let (Some(service),Some(registry))=(TASKS.get(),REGISTRY.get()) else{return secure_headers(StatusCode::SERVICE_UNAVAILABLE)};
    let Ok(permit)=service.slots.try_acquire() else{return secure_headers(StatusCode::CONFLICT)};
    // Keep permit and audit completion in the blocking task even if the
    // browser disconnects. Never include request/receipt/error in audit.
    audit_actor(&state.0,"external_plugin_task_requested",&actor.user);
    let result=tokio::task::spawn_blocking(move||{
        let _permit=permit;
        // Persist before any side effect. A duplicate invocation is never
        // executed again, including after server restart or browser retry.
        if private_journal(&service.journal,&service.config).is_err(){return (StatusCode::SERVICE_UNAVAILABLE,None);}
        if std::fs::symlink_metadata(service.journal.join(format!("{job}.start"))).is_ok(){
            return (StatusCode::CONFLICT,None);
        }
        let Ok(config)=load_tasks(&service.config) else{return (StatusCode::SERVICE_UNAVAILABLE,None);};
        let (task,revision)=match confirmed_task(&config,&id,&body.confirm){
            Ok(v)=>v,
            Err(status)=>{
                audit_actor(&state.0,"external_plugin_task_failed",&actor.user);
                return (status,None);
            }
        };
        // Reject unqualified isolated writer roles before a service journal
        // claim, instead of exposing a misleading runnable task.
        if task.execution_blocked_reason().is_some(){
            audit_actor(&state.0,"external_plugin_task_approval_denied",&actor.user);
            return (StatusCode::FORBIDDEN,None);
        }
        let Ok(raw)=task.request_bytes() else{return (StatusCode::UNPROCESSABLE_ENTITY,None);};
        let Ok(request)=browse_request(task,&raw,body.page.as_ref()) else{return (StatusCode::UNPROCESSABLE_ENTITY,None);};
        // Different pages are not comparable historical work estimates.
        let estimate=if task.browse_pagination{None}else{previous_duration(&service.journal,&id,&revision)};
        if journal_begin(&service.journal,&job,&id,&revision).is_err(){return (StatusCode::SERVICE_UNAVAILABLE,None);}
        let started=Instant::now();
        let telemetry=multi_backup_core::task_progress::Shared::default();
        {
            let Ok(mut running)=RUNNING.lock() else{return (StatusCode::SERVICE_UNAVAILABLE,None);};
            *running=Some(Running{invocation:job.clone(),task:id.clone(),started,timeout:task.timeout_seconds,estimate,telemetry:telemetry.clone()});
        }
        let _running=RunningGuard;
        let result=multi_backup_core::task_progress::scope(telemetry,||run_task(service,registry,task,&request));
        let saved=journal_finish(&service.journal,&job,result.is_ok(),started.elapsed().as_secs().max(1));
        audit_actor(&state.0,if result.is_ok(){"external_plugin_task_succeeded"}else{"external_plugin_task_failed"},&actor.user);
        if saved.is_err(){return (StatusCode::SERVICE_UNAVAILABLE,None);}
        match result{Ok(receipt)=>(StatusCode::OK,Some(json!({"completed":true,"invocation":job,"receipt":receipt}))),
            Err(_)=>(StatusCode::UNPROCESSABLE_ENTITY,None)}
    }).await;
    match result{
        Ok((_,Some(receipt)))=>secure_headers(Json(receipt)),
        Ok((status,None))=>secure_headers(status),
        Err(_)=>secure_headers(StatusCode::SERVICE_UNAVAILABLE)
    }
}
pub async fn job_status(State(state):State<AppState>,headers:HeaderMap,Path(id):Path<String>)->Response{
    let Some((_,actor))=session(&headers,&state.0).await else{return secure_headers(StatusCode::UNAUTHORIZED)};
    if actor.user!=state.0.name{return secure_headers(StatusCode::FORBIDDEN);}
    if !invocation(&id){return secure_headers(StatusCode::BAD_REQUEST);}
    let Some(service)=TASKS.get() else{return secure_headers(StatusCode::SERVICE_UNAVAILABLE)};
    match tokio::task::spawn_blocking(move||{
        private_journal(&service.journal,&service.config)?;
        let mut value=journal_status(&service.journal,&id)?;
        if value["state"]=="unresolved"{
            if let Ok(running)=RUNNING.lock(){
                if let Some(r)=running.as_ref().filter(|r|r.invocation==id&&value["task"]==r.task){
                    value["state"]=json!("running");
                    let mut p=progress(r.started.elapsed().as_secs(),r.estimate,r.timeout);
                    if let Some(view)=r.telemetry.try_lock().ok().and_then(|t|t.view(Instant::now())){
                        // Current measured work supersedes history. Until
                        // all phases have totals, never call this job-wide %.
                        p["estimated_percent"]=serde_json::Value::Null;
                        p["eta_seconds"]=serde_json::Value::Null;
                        p["eta_basis"]=json!("unavailable");
                        p["phase"]=json!(view.phase.name());
                        p["phase_done_bytes"]=json!(view.done);
                        p["phase_total_bytes"]=json!(view.total);
                        p["phase_percent"]=json!((view.total>0).then(||100.0*view.done as f64/view.total as f64));
                        p["phase_eta_seconds"]=json!(view.eta_seconds);
                        p["phase_bytes_per_second"]=json!(view.bytes_per_second);
                        p["stalled"]=json!(view.stalled);
                    }
                    for (k,v) in p.as_object().unwrap(){value[k]=v.clone();}
                }
            }
        }
        Ok::<_,Box<dyn std::error::Error+Send+Sync>>(value)
    }).await{
        Ok(Ok(value))=>secure_headers(Json(value)),
        _=>secure_headers(StatusCode::NOT_FOUND)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[cfg(unix)]
    #[test]fn invocation_is_durable_nonreplayed_and_fail_closed(){
        let dir=tempfile::tempdir().unwrap();
        let id="a".repeat(32);
        journal_begin(dir.path(),&id,"backup","test").unwrap();
        assert_eq!(journal_status(dir.path(),&id).unwrap()["state"],"unresolved");
        assert!(journal_begin(dir.path(),&id,"backup","test").is_err());
        journal_finish(dir.path(),&id,true,12).unwrap();
        assert_eq!(journal_status(dir.path(),&id).unwrap()["state"],"completed");
        assert!(journal_finish(dir.path(),&id,false,12).is_err());
        let next="b".repeat(32);
        journal_begin(dir.path(),&next,"restore","test").unwrap();
        journal_finish(dir.path(),&next,false,100).unwrap();
        assert_eq!(journal_status(dir.path(),&next).unwrap()["state"],"failed_requires_reconciliation");
        let third="c".repeat(32);
        journal_begin(dir.path(),&third,"backup","test").unwrap();
        assert!(journal_status(dir.path(),"../x").is_err());
        assert_eq!(journal_status(dir.path(),&third).unwrap()["state"],"unresolved");
    }
    #[test]fn eta_is_historical_and_never_false_completion(){
        assert_eq!(estimated_duration(vec![30,10,20]),Some(20));
        assert_eq!(estimated_duration(vec![]),None);
        assert_eq!(progress(5,Some(20),60)["eta_seconds"],15);
        assert_eq!(progress(5,Some(20),60)["estimated_percent"],25);
        assert!(progress(20,Some(20),60)["estimated_percent"].is_null());
        assert!(progress(20,Some(20),60)["eta_seconds"].is_null());
        assert!(progress(70,None,60)["progress_percent"].is_null());
        assert_eq!(progress(70,None,60)["timeout_remaining_seconds"],0);
    }
    #[test]fn signed_browse_page_cannot_change_operator_authority(){
        let mut task:Task=serde_json::from_value(json!({"plugin":"box","role":"b-in","digest":"a".repeat(64),
            "request":"/private/request","request_sha256":"b".repeat(64),"timeout_seconds":30})).unwrap();
        let base=br#"{"operation":"cloud-folder-browse-v1","profile":"/private/profile","limit":40,"confirm":"BROWSE-CLOUD:box:123:-:456"}"#;
        let page=BrowsePage{offset:40,snapshot_sha256:Some("c".repeat(64))};
        assert!(browse_request(&task,base,Some(&page)).is_err());
        let old=task.revision("browse");task.browse_pagination=true;assert_ne!(old,task.revision("browse"));
        let first:serde_json::Value=serde_json::from_slice(&browse_request(&task,base,None).unwrap()).unwrap();
        assert_eq!(first["offset"],0);assert!(first.get("snapshot_sha256").is_none());
        let next:serde_json::Value=serde_json::from_slice(&browse_request(&task,base,Some(&page)).unwrap()).unwrap();
        assert_eq!(next["profile"],"/private/profile");assert_eq!(next["offset"],40);assert_eq!(next["snapshot_sha256"],"c".repeat(64));
        let back:serde_json::Value=serde_json::from_slice(&browse_request(&task,base,Some(&BrowsePage{offset:0,snapshot_sha256:Some("c".repeat(64))})).unwrap()).unwrap();
        assert_eq!(back["offset"],0);assert_eq!(back["snapshot_sha256"],"c".repeat(64));
        assert!(browse_request(&task,base,Some(&BrowsePage{offset:1,snapshot_sha256:None})).is_err());
        assert!(browse_request(&task,base,Some(&BrowsePage{offset:4097,snapshot_sha256:Some("c".repeat(64))})).is_err());
        assert!(browse_request(&task,base,Some(&BrowsePage{offset:1,snapshot_sha256:Some("z".repeat(64))})).is_err());
        assert!(browse_request(&task,br#"{"operation":"cloud-folder-browse-v1","profile":"/private/profile","limit":40,"confirm":"x","offset":0}"#,None).is_err());
        assert!(serde_json::from_str::<Confirmation>(r#"{"confirm":"x","page":{"offset":1,"profile":"/other"}}"#).is_err());
        task.role="r-out".into();assert!(browse_request(&task,base,None).is_err());
    }
    #[test]fn linked_browse_scopes_reject_cross_account_and_wrong_folder(){
        let task:Task=serde_json::from_value(json!({"plugin":"dropbox","role":"b-in","digest":"a".repeat(64),
            "request":"/private/request","request_sha256":"b".repeat(64),"timeout_seconds":30,"browse_pagination":true})).unwrap();
        let scope=|confirm:&str|scope_of(&task,&serde_json::to_vec(&json!({"operation":"cloud-folder-browse-v1",
            "profile":"/private/profile","limit":40,"confirm":confirm})).unwrap()).unwrap();
        let p=scope("BROWSE-CLOUD:dropbox:dbid:account:-:id:parent");
        let c=scope("BROWSE-CLOUD:dropbox:dbid:account:-:id:child");
        assert!(linked_scope_matches("dropbox",&p,&c,"id:child"));
        assert!(!linked_scope_matches("dropbox",&p,&c,"id:other"));
        assert!(!linked_scope_matches("dropbox",&p,&scope("BROWSE-CLOUD:dropbox:dbid:other:-:id:child"),"id:child"));
        assert!(!linked_scope_matches("dropbox",&p,&p,"id:parent"));
        let p=("config".into(),"icloud:".into());
        let c=("config".into(),"icloud:child".into());
        assert!(linked_scope_matches("icloud",&p,&c,"child"));
        assert!(!linked_scope_matches("icloud",&p,&c,"../child"));
        assert!(!linked_scope_matches("icloud",&p,&("other".into(),c.1.clone()),"child"));
        assert!(!linked_scope_matches("icloud",&c,&("config".into(),"icloud:other/grandchild".into()),"grandchild"));
        assert!(linked_scope_matches("icloud",&c,&("config".into(),"icloud:child/grandchild".into()),"grandchild"));
    }
    #[test]fn browse_graph_rejects_cycles_and_unknown_parents(){
        let make=|parent:Option<&str>,folder:&str|json!({"plugin":"box","role":"b-in","digest":"a".repeat(64),
            "request":"/private/missing","request_sha256":"b".repeat(64),"timeout_seconds":30,
            "browse_pagination":true,"browse_parent":parent.map(|p|json!({"task":p,"folder":folder}))});
        let file:TaskFile=serde_json::from_value(json!({"schema":1,"tasks":{"a":make(Some("b"),"1"),"b":make(Some("a"),"2")}})).unwrap();
        assert!(validate_browse_graph(&file).is_err());
        let file:TaskFile=serde_json::from_value(json!({"schema":1,"tasks":{"a":make(Some("missing"),"1")}})).unwrap();
        assert!(validate_browse_graph(&file).is_err());
    }
    #[cfg(unix)]
    #[test]fn provisioned_browse_graph_accepts_exact_links_and_rejects_tampering(){
        use std::os::unix::fs::PermissionsExt;
        let dir=tempfile::tempdir().unwrap();
        let make=|id:&str,folder:&str,parent:Option<(&str,&str)>|{
            let path=dir.path().join(format!("{id}.json"));
            let body=serde_json::to_vec(&json!({"operation":"cloud-folder-browse-v1","profile":"/private/profile",
                "limit":40,"confirm":format!("BROWSE-CLOUD:box:123:-:{folder}")})).unwrap();
            std::fs::write(&path,&body).unwrap();
            std::fs::set_permissions(&path,std::fs::Permissions::from_mode(0o600)).unwrap();
            json!({"plugin":"box","role":"b-in","digest":"a".repeat(64),"request":path,
                "request_sha256":hex::encode(Sha256::digest(&body)),"timeout_seconds":30,
                "browse_pagination":true,"browse_parent":parent.map(|(task,folder)|json!({"task":task,"folder":folder}))})
        };
        let mut data=json!({"schema":1,"tasks":{"root":make("root","100",None),"child":make("child","101",Some(("root","101")))}});
        let file:TaskFile=serde_json::from_value(data.clone()).unwrap();
        assert!(validate_browse_graph(&file).is_ok());
        let published=public_tasks(&file);
        let rows=published.as_array().unwrap();
        let child=rows.iter().find(|r|r["id"]=="child").unwrap();
        assert_eq!(child["browse_parent"],json!({"task":"root","folder":"101"}));
        assert!(!published.to_string().contains("/private/profile"));
        assert!(!published.to_string().contains("child.json"));
        let original=file.tasks["child"].revision("child");
        data["tasks"]["child"]["browse_parent"]["folder"]=json!("102");
        let bad:TaskFile=serde_json::from_value(data.clone()).unwrap();
        assert_ne!(bad.tasks["child"].revision("child"),original);
        assert!(validate_browse_graph(&bad).is_err());
        data["tasks"]["child"]["browse_parent"]["folder"]=json!("101");
        data["tasks"]["duplicate"]=make("duplicate","101",Some(("root","101")));
        assert!(validate_browse_graph(&serde_json::from_value(data.clone()).unwrap()).is_err());
        data["tasks"].as_object_mut().unwrap().remove("duplicate");
        std::fs::write(dir.path().join("child.json"),b"tamper").unwrap();
        assert!(validate_browse_graph(&serde_json::from_value(data).unwrap()).is_err());
    }
    #[test]fn service_inventory_exposes_local_only_roles_as_non_runnable(){
        for plugin in ["afs","icloud","box"]{
            for role in ["b-in","b-out","r-in","r-out"]{
                let task:Task=serde_json::from_value(json!({"plugin":plugin,"role":role,"digest":"a".repeat(64),
                    "request":"/private/request","request_sha256":"b".repeat(64),"timeout_seconds":30})).unwrap();
                let blocked=matches!(plugin,"afs"|"icloud")&&matches!(role,"b-out"|"r-out");
                assert_eq!(task.execution_blocked_reason().is_some(),blocked);
                let file=TaskFile{schema:1,tasks:BTreeMap::from([("candidate".into(),task)])};
                assert_eq!(public_tasks(&file)[0]["execution_blocked_reason"].is_string(),blocked);
            }
        }
    }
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
        let rev=task.revision("test");
        let confirm=format!("RUN:test:{rev}");
        assert!(confirmed_task(&file,"test",&confirm).is_ok());
        assert_eq!(confirmed_task(&file,"test","wrong").err(),Some(StatusCode::UNPROCESSABLE_ENTITY));
        assert_eq!(confirmed_task(&file,"unknown",&confirm).err(),Some(StatusCode::UNPROCESSABLE_ENTITY));
        value["tasks"]["test"]["timeout_seconds"]=json!(11);write(&value);
        let changed=load_tasks(&config).unwrap();
        assert_ne!(changed.tasks["test"].revision("test"),rev);
        assert_eq!(confirmed_task(&changed,"test",&confirm).err(),Some(StatusCode::UNPROCESSABLE_ENTITY));
        std::fs::write(&request,b"tamper").unwrap();assert!(task.request_bytes().is_err());
        value["tasks"]["test"]["role"]=json!("admin");write(&value);assert!(load_tasks(&config).is_err());
        assert!(!token("../test")&&!token("a/b")&&!token(""));
    }
}
