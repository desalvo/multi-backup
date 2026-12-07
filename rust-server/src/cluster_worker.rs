//! Opt-in replica executor for Rust filesystem input plugins. A cluster
//! coordinator claim only controls admission: a second durable write fence
//! is still needed before production exactly-once semantics can be claimed.
//! Unsupported plugins and transports FAIL CLOSED.
use crate::cluster::{Database,Lease};
use multi_backup_core::{
    chunk_store::BackupKind,
    local_recovery::{Report,Kind},
    execution_policy::ExecutionLimits,
    plugin_executor,plugins::GpfsAccess
};
use serde::Deserialize;
use serde_json::{json,Value};
use std::{error::Error,path::PathBuf,
    sync::{Arc,Mutex,mpsc,atomic::{AtomicBool,Ordering}},
    thread,time::{Duration,Instant}};
type Res<T>=Result<T,Box<dyn Error+Send+Sync>>;
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
struct FilesystemSpec {
    source:PathBuf,
    store:PathBuf,
    identity:PathBuf,
    label:String,
    #[serde(default="default_namespace")]namespace:String,
    #[serde(default)]top_namespace:String,
    #[serde(default)]mode:BackupKind,
    #[serde(default)]parent_id:Option<String>,
    #[serde(default)]snapshot_attested:bool,
    #[serde(default)]gpfs_access:Option<String>,
    #[serde(default)]signed:Option<SignedFilesystem>
}
#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
struct SignedFilesystem{
    profile:PathBuf,module_sha256:String,timeout_seconds:u64,
    #[serde(default="default_checkpoint_seconds")]checkpoint_timeout_seconds:u64
}
fn default_checkpoint_seconds()->u64{5}
fn default_namespace()->String{"files".into()}
#[derive(Clone)]
pub(crate) struct RecoveryContext{
    pub report:Report,
    pub identity:PathBuf,
    /// Optional explicit legacy alias for the primary authenticated store.
    pub primary_alias:Option<String>,
}
impl RecoveryContext{
    pub(crate) fn matches_store(&self,storage:&str,id:&str)->bool{
        storage==id || (self.primary_alias.as_deref()==Some(storage) &&
            self.report.primary_id().is_ok_and(|primary|primary==id))
    }
    fn resolve(&self,lease:&Lease,local:bool,profile:&mut FilesystemSpec)->Res<()>{
        if local{
            let (store,id)=self.report.resolve_checked(&profile.store,Kind::Store,&self.identity)?;
            if !self.matches_store(&lease.storage_id,&id){return Err("Job storage ID does not match authenticated local store".into());}
            profile.store=store;profile.identity=self.identity.clone();
        }
        // POSIX is a server-local source, never silently read a stale path.
        // Network plugins retain their provider paths and existing mount probes.
        if lease.plugin_id=="posix"{
            profile.source=self.report.resolve_checked(&profile.source,Kind::Directory,&self.identity)?.0;
        }
        Ok(())
    }
    pub(crate) fn validate_local_job(&self,lease:&Lease)->Res<()>{
        if lease.source_transport!="server_local"||!matches!(lease.plugin_id.as_str(),
            "posix"|"nfs"|"smb"|"sshfs"|"gpfs"|"cephfs"|"glusterfs"|"lustre"){
            return Err("Local ownership transfer contains unsupported jobs; reconcile them separately".into());
        }
        let mut profile:FilesystemSpec=serde_json::from_value(lease.spec.clone())?;
        self.resolve(lease,true,&mut profile)
    }
}

pub(crate) fn run(lease:&Lease,live:&dyn Fn(bool)->Result<(),String>,recovery:Option<(&RecoveryContext,bool)>)->Res<Value>{
    live(true)?;
    // SSH/agent delegated work is deliberately executed only via a
    // separately authorized agent dispatch route, not as a shell on a pod.
    if lease.source_transport!="server_local"{
        return Err("Replica direct executor supports server_local only; remote dispatch requires approved transport integration".into());
    }
    if !matches!(lease.plugin_id.as_str(),"posix"|"nfs"|"smb"|"sshfs"|"gpfs"|"cephfs"|"glusterfs"|"lustre"){
        return Err("Input plugin is not supported by Rust filesystem executor".into());
    }
    let limits:ExecutionLimits=serde_json::from_value(lease.limits.clone())?;
    limits.validate().map_err(|x|->Box<dyn Error+Send+Sync>{x.into()})?;
    limits.check_host().map_err(|x|->Box<dyn Error+Send+Sync>{x.into()})?;
    let mut profile:FilesystemSpec=serde_json::from_value(lease.spec.clone())?;
    if let Some((context,local))=recovery{context.resolve(lease,local,&mut profile)?;}
    if !profile.source.is_absolute()||!profile.store.is_absolute()||
       !profile.identity.is_absolute(){
        return Err("Cluster filesystem paths must be absolute".into());
    }
    if multi_backup_core::dynamic_plugins::signed_only_mounted(&lease.plugin_id){return Err("Static mounted execution retired; signed cluster provision required".into());}
    if profile.signed.is_some(){return Err("Signed cluster task requires owned coordinator guard; no static fallback".into());}
    let access=profile.gpfs_access.as_deref().map(GpfsAccess::parse)
        .transpose()?;
    // Recheck identity before forced publication checkpoints; keep lease check
    // even for legacy/external jobs. Source bytes are not authenticated by a marker.
    let last_host_check=Mutex::new(Instant::now());
    let checked=|force:bool|->Result<(),String>{
        live(force)?;
        {
            let mut last=last_host_check.lock().map_err(|_|"Host check poisoned")?;
            if force||last.elapsed()>=Duration::from_secs(1){
                limits.check_host()?;
                *last=Instant::now();
            }
        }
        if force{
            if let Some((context,local))=recovery{
                let mut current:FilesystemSpec=serde_json::from_value(lease.spec.clone()).map_err(|e|e.to_string())?;
                context.resolve(lease,local,&mut current).map_err(|e|e.to_string())?;
                if current.store!=profile.store||current.source!=profile.source{return Err("Resolved job path changed".into());}
            }
        }
        Ok(())
    };
    let snapshot=plugin_executor::backup_limited(&lease.plugin_id,"posix",
        &profile.source,&profile.store,&profile.identity,&profile.label,
        &profile.namespace,&profile.top_namespace,
        profile.snapshot_attested,access,profile.mode,
        profile.parent_id.as_deref(),false,&checked,limits.max_transfer_bytes_per_sec)?;
    Ok(json!({"backup_id":snapshot.id,"label":snapshot.label,
        "logical_files":snapshot.entries.len(),"transport":"server_local",
        "replica_lease_attempt":lease.attempts}))
}
/// Explicit signed mode. Provisioned module runtime comes from operator
/// configuration, never the queued job. No downgrade on validation failure.
fn run_signed(lease:&Lease,live:multi_backup_core::lease_checkpoint::Authority,recovery:Option<(&RecoveryContext,bool)>)->Res<Value>{
    use multi_backup_core::{chunk_store::Store,dynamic_plugins,protected_config};
    use zeroize::Zeroizing;
    live(true)?;
    if lease.source_transport!="server_local"||!matches!(lease.plugin_id.as_str(),"posix"|"nfs"|"smb"|"sshfs"|"gpfs"|"cephfs"|"glusterfs"|"lustre"|"webdav"){
        return Err("Unsupported signed cluster filesystem transport".into());
    }
    let limits:ExecutionLimits=serde_json::from_value(lease.limits.clone())?;
    limits.validate()?;limits.check_host()?;
    let mut profile:FilesystemSpec=serde_json::from_value(lease.spec.clone())?;
    if let Some((context,local))=recovery{context.resolve(lease,local,&mut profile)?;}
    let signed=profile.signed.as_ref().ok_or("Missing signed cluster provision")?;
    if !(1..=1800).contains(&signed.timeout_seconds)||!(1..=60).contains(&signed.checkpoint_timeout_seconds)||
       signed.checkpoint_timeout_seconds>signed.timeout_seconds||!profile.snapshot_attested||
       !profile.source.is_absolute()||!profile.store.is_absolute()||!profile.identity.is_absolute()||!signed.profile.is_absolute(){
        return Err("Invalid signed cluster filesystem provision".into());
    }
    if (profile.mode==BackupKind::Incremental)!=profile.parent_id.is_some(){return Err("Explicit matching backup mode and parent required".into());}
    let raw=Zeroizing::new(protected_config::read_owner_only(&signed.profile,16384)?);
    let p:Value=serde_json::from_slice(&raw)?;
    if p["provider"].as_str()!=Some(lease.plugin_id.as_str())||p["mount"].as_str()!=profile.source.to_str()||
       p["access"]!="backup-read"||p["snapshot_attested"]!=true{
        return Err("Signed profile does not match exact resolved cluster source".into());
    }
    if lease.plugin_id=="gpfs"{
        let access=profile.gpfs_access.as_deref().map(GpfsAccess::parse).transpose()?.ok_or("Explicit GPFS CES protocol required")?;
        let fs=p["fs_type"].as_str().ok_or("Missing GPFS filesystem type")?;
        // Preserve the existing independently attested protocol check.
        let evidence=multi_backup_core::mount_probe::probe("gpfs",&profile.source,Some(access))?;
        if evidence.fs_type!=fs{return Err("GPFS CES protocol differs".into());}
    }
    let store=Store::open(&profile.store,&profile.identity)?;
    let storage=store.storage_id();
    if let Some((context,_))=recovery{
        if !context.matches_store(&lease.storage_id,&storage){return Err("Cluster store identity differs".into());}
    }else if storage!=lease.storage_id{return Err("Cluster store identity differs".into());}
    // Snapshot the private profile; the worker reads these exact bytes, not
    // a mutable provider profile pathname from the queue.
    use std::io::Write;
    // The mounted adapter requires an owner-private profile parent.
    let dir=tempfile::tempdir()?;
    let mut pinned=tempfile::NamedTempFile::new_in(dir.path())?;
    pinned.write_all(&raw)?;pinned.as_file().sync_all()?;
    let path=dir.path().join("mount.json");
    pinned.persist_noclobber(&path).map_err(|e|e.error)?;
    let request=Zeroizing::new(serde_json::to_vec(&json!({"operation":"tree-backup-v1","profile":path,
        "root":profile.store,"identity":profile.identity,"storage_id":storage,"label":profile.label,
        "namespace":profile.namespace,"top_namespace":profile.top_namespace,"parent_id":profile.parent_id,
        "max_transfer_bps":limits.max_transfer_bytes_per_sec,"lease_guard_required":true}))?);
    let env_path=|name:&str|->Res<PathBuf>{let p=PathBuf::from(std::env::var_os(name).ok_or("Missing operator signed module runtime")?);
        if !p.is_absolute(){return Err("Absolute signed runtime required".into());}Ok(p)};
    let root=env_path("MULTI_BACKUP_PLUGIN_DIR")?;let policy=env_path("MULTI_BACKUP_PLUGIN_POLICY")?;let host=env_path("MULTI_BACKUP_PLUGIN_HOST")?;
    let original_source=profile.source.clone();let original_store=profile.store.clone();
    let recovery=recovery.map(|(context,local)|(context.clone(),local));
    let owned_lease:Lease=serde_json::from_value(serde_json::to_value(lease)?)?;
    let last_host_check=Mutex::new(Instant::now());
    let authority:multi_backup_core::lease_checkpoint::Authority=Arc::new(move|force|{
        live(force)?;
        let mut last=last_host_check.lock().map_err(|_|"Host check poisoned")?;
        if force||last.elapsed()>=Duration::from_secs(1){limits.check_host()?;*last=Instant::now();}
        drop(last);
        if force{
            if let Some((context,local))=recovery.as_ref(){
                let mut current:FilesystemSpec=serde_json::from_value(owned_lease.spec.clone()).map_err(|e|e.to_string())?;
                context.resolve(&owned_lease,*local,&mut current).map_err(|e|e.to_string())?;
                if current.store!=original_store||current.source!=original_source{return Err("Resolved job path changed".into());}
            }
        }
        Ok(())
    });
    let receipt=dynamic_plugins::execute_local_guarded(&root,&policy,&lease.plugin_id,&host,&request,
        Duration::from_secs(signed.timeout_seconds),&signed.module_sha256,signed.checkpoint_timeout_seconds,authority)?;
    if receipt["plugin"]!=lease.plugin_id||receipt["direction"]!="b-in"||receipt["operation"]!="tree-backup-v1"||
       receipt["storage_id"]!=storage||receipt["verified"]!=true||receipt["lease_checkpoints"]!=true{
        return Err("Signed cluster receipt mismatch; reconcile before retry".into());
    }
    let backup=receipt["id"].as_str().filter(|s|s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))).ok_or("Invalid signed backup ID")?;
    let count=receipt["entries"].as_u64().ok_or("Missing signed file count")?;
    Ok(json!({"backup_id":backup,"label":profile.label,"logical_files":count,"transport":"server_local",
        "replica_lease_attempt":lease.attempts,"signed_worker":true}))
}
fn route(lease:&Lease,guard:multi_backup_core::lease_checkpoint::Authority,recovery:Option<(&RecoveryContext,bool)>)->Res<Value>{
    if multi_backup_core::dynamic_plugins::signed_only_mounted(&lease.plugin_id)||lease.spec.get("signed").is_some(){run_signed(lease,guard,recovery)}
    else{run(lease,&*guard,recovery)}
}
fn execute(db:Database,replica:String,lease:Lease,recovery:Option<RecoveryContext>){
    let lost=Arc::new(AtomicBool::new(false));
    let cloned=db.clone();
    let job_id=lease.job_id.clone();
    let token=lease.token.clone();
    let id=replica.clone();
    let lost_heartbeat=lost.clone();
    let (stop,stop_receiver)=mpsc::channel::<()>();
    let renewal=thread::spawn(move||{
        while stop_receiver.recv_timeout(Duration::from_secs(20)).is_err(){
            if !matches!(cloned.renew(&id,&job_id,&token,120),Ok(true)){
                lost_heartbeat.store(true,Ordering::Release);
                break;
            }
        }
    });
    let check_db=db.clone();
    let check_replica=replica.clone();
    let check_job=lease.job_id.clone();
    let check_token=lease.token.clone();
    let checkpoint=Mutex::new(Instant::now()-Duration::from_secs(10));
    let lost_guard=lost.clone();
    let guard:multi_backup_core::lease_checkpoint::Authority=Arc::new(move|force:bool|->Result<(),String>{
        if lost_guard.load(Ordering::Acquire){
            return Err("Lost cluster writer lease; stop before manifest publication".into());
        }
        let mut last=checkpoint.lock().map_err(|_|"Lease guard poisoned")?;
        if force || last.elapsed()>Duration::from_secs(2){
            let valid=check_db.is_current(&check_replica,&check_job,&check_token)
                .map_err(|_|"Cluster database unreachable; refusing writes")?;
            if !valid{
                lost_guard.store(true,Ordering::Release);
                return Err("Writer lease no longer current".into());
            }
            *last=Instant::now();
        }
        Ok(())
    });
    let result=if let Some(context)=recovery.as_ref(){
        match db.job_storage_is_local(&replica,&lease.storage_id){
            Ok(local)=>route(&lease,guard.clone(),Some((context,local))),
            Err(e)=>Err(e)
        }
    }else{route(&lease,guard.clone(),None)};
    let _=stop.send(());
    let _=renewal.join();
    // A lost lease may have been reassigned. Refuse to report success or
    // mutate another replica's state. The extra write fence for ciphertext
    // manifests is a BLOCKER, not a claimed implemented feature.
    if lost.load(Ordering::Acquire){
        eprintln!("Cluster job {} lost lease, requires reconciliation",lease.job_id);
        return;
    }
    // A signed provider error may follow an externally visible manifest.
    // Leave the fenced running record for expired-lease quarantine rather
    // than record an ordinary failed job that an operator might retry.
    if (multi_backup_core::dynamic_plugins::signed_only_mounted(&lease.plugin_id)||lease.spec.get("signed").is_some())&&result.is_err(){
        eprintln!("Signed cluster job {} requires reconciliation; no automatic retry",lease.job_id);
        return;
    }
    let (success,details)=match result{
        Ok(value)=>(true,value),
        Err(error)=>(false,json!({"error":error.to_string()}))
    };
    if !matches!(db.finish(&replica,&lease.job_id,&lease.token,success,&details),Ok(true)){
        eprintln!("Cluster job {} could not commit fenced result",lease.job_id);
    }
}
/// Called once at replica startup only when the administrator opts in.
/// With a local volume, the PG claim guarantees that only its registered
/// owner replica can take the work; shared storage jobs may run on any
/// registered capable healthy replica.
pub(crate) fn maximum_active_jobs(raw:Option<&str>)->Result<usize,String>{
    let max=match raw{
        Some(value)=>value.parse::<usize>()
            .map_err(|_|"MULTI_BACKUP_CLUSTER_MAX_ACTIVE_JOBS must be 1..64")?,
        None=>4
    };
    if !(1..=64).contains(&max){
        return Err("MULTI_BACKUP_CLUSTER_MAX_ACTIVE_JOBS must be 1..64".into());
    }
    Ok(max)
}
pub(crate) fn validate_capacity_against_advertised(budget:u16,raw:Option<&str>)
    ->Result<usize,String>{
    let local=maximum_active_jobs(raw)?;
    if !(1..=64).contains(&budget)||local>usize::from(budget){
        return Err("Local active job limit must fit the advertised replica capacity (1..64)".into());
    }
    Ok(local)
}
/// Every active job holds a local permit from BEFORE the PostgreSQL claim
/// until all lease and result reconciliation has finished. This prevents
/// unbounded spawn_blocking tasks and false resource-limit compliance.
pub async fn spawn(db:Database,replica:String,recovery:Option<RecoveryContext>){
    let max=match maximum_active_jobs(
        std::env::var("MULTI_BACKUP_CLUSTER_MAX_ACTIVE_JOBS").ok().as_deref()){
        Ok(max)=>max,
        Err(error)=>{eprintln!("Cluster worker disabled: {error}");return;}
    };
    let permits=Arc::new(tokio::sync::Semaphore::new(max));
    let mut timer=tokio::time::interval(Duration::from_secs(3));
    loop{
        timer.tick().await;
        // Never claim another durable queued job if all local execution
        // slots are occupied. The queued job stays recoverable in PG.
        let permit=match permits.clone().try_acquire_owned(){
            Ok(permit)=>permit,
            Err(_)=>continue,
        };
        let local=db.clone();
        let id=replica.clone();
        let next=tokio::task::spawn_blocking(move||{
            let quarantined=local.quarantine_expired()?;
            if quarantined>0{
                eprintln!("Quarantined {quarantined} expired distributed jobs: reconciliation required before reuse");
            }
            local.claim(&id,120)
        }).await;
        match next{
            Ok(Ok(Some(lease)))=>{
                let db=db.clone();
                let id=replica.clone();
                let recovery=recovery.clone();
                tokio::task::spawn_blocking(move||{
                    // Keep permit across the complete sync executor,
                    // heartbeat stop/join and PostgreSQL finish.
                    let _permit=permit;
                    execute(db,id,lease,recovery);
                });
            }
            Ok(Ok(None))=>{drop(permit);}
            _=>{
                drop(permit);
                eprintln!("Cluster queue unavailable; refusing new assignment");
            }
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn bounded_worker_slots_fail_closed_on_invalid_config(){
        assert_eq!(maximum_active_jobs(None).unwrap(),4);
        assert_eq!(maximum_active_jobs(Some("1")).unwrap(),1);
        assert_eq!(maximum_active_jobs(Some("64")).unwrap(),64);
        for invalid in ["","0","65","-1","99","not-a-number","1.2"]{
            assert!(maximum_active_jobs(Some(invalid)).is_err());
        }
        assert!(validate_capacity_against_advertised(4,Some("4")).is_ok());
        assert!(validate_capacity_against_advertised(4,Some("5")).is_err());
        assert!(validate_capacity_against_advertised(0,Some("1")).is_err());
        assert!(validate_capacity_against_advertised(65,Some("1")).is_err());
    }
    #[tokio::test]
    async fn local_semaphore_exhaustion_does_not_grant_extra_job_claims(){
        let slots=Arc::new(tokio::sync::Semaphore::new(1));
        let occupied=slots.clone().try_acquire_owned().unwrap();
        assert!(slots.clone().try_acquire_owned().is_err());
        drop(occupied);
        assert!(slots.clone().try_acquire_owned().is_ok());
    }
    #[test]fn malformed_signed_provision_never_falls_back(){
        let lease=Lease{job_id:"j1".into(),plugin_id:"posix".into(),storage_id:"s".into(),source_transport:"server_local".into(),
            spec:json!({"source":"/missing","store":"/missing","identity":"/missing/key","label":"test","signed":null}),
            limits:serde_json::to_value(ExecutionLimits::default()).unwrap(),token:"t".into(),attempts:1};
        assert!(route(&lease,Arc::new(|_|Ok(())),None).unwrap_err().to_string().contains("Missing signed"));
    }
    #[test]fn retired_mounted_providers_cannot_fall_back_without_signed_provision(){
        for plugin in multi_backup_core::dynamic_plugins::SIGNED_ONLY_MOUNTED_IDS{
            let lease=Lease{job_id:"j1".into(),plugin_id:(*plugin).into(),storage_id:"s".into(),source_transport:"server_local".into(),
                spec:json!({"source":"/missing","store":"/missing","identity":"/missing/key","label":"test"}),
                limits:serde_json::to_value(ExecutionLimits::default()).unwrap(),token:"t".into(),attempts:1};
            assert!(route(&lease,Arc::new(|_|Ok(())),None).unwrap_err().to_string().contains("Missing signed"));
        }
    }
    #[test]fn nonlocal_and_unsupported_work_is_denied(){
        let make=|plugin:&str,transport:&str|Lease{
            job_id:"j1".into(),plugin_id:plugin.into(),storage_id:"s".into(),
            source_transport:transport.into(),spec:json!({}),
            limits:serde_json::to_value(ExecutionLimits::default()).unwrap(),
            token:"t".into(),attempts:1
        };
        assert!(run(&make("afs","ssh_agentless"),&|_|Ok(()),None).is_err());
        assert!(run(&make("github","server_local"),&|_|Ok(()),None).is_err());
    }
}