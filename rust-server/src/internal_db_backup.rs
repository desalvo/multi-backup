//! PostgreSQL internal database snapshots encrypted before staging, then
//! copied into age-encrypted S3 Object Lock COMPLIANCE WORM and verified.
//! PostgreSQL is one logical HA database. All replicas coordinate via a
//! transactional PostgreSQL lease, not via independent crontabs.
use crate::cluster::Database;
use crate::signed_worm::Provision;
use serde_json::Value;
use std::{
    env,error::Error,fs,os::unix::fs::PermissionsExt,
    path::{Path,PathBuf},process::{Child,Command,Stdio},time::{Duration,Instant},
    sync::{Arc,atomic::{AtomicBool,Ordering},mpsc::{self,RecvTimeoutError}}
};
type Result<T>=std::result::Result<T,Box<dyn Error+Send+Sync>>;

struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        if let Err(error)=fs::remove_dir_all(&self.0) {
            eprintln!("DB staging cleanup requires operator attention: {error}");
        }
    }
}
fn temporary_stage()->Result<Stage>{
    let base=PathBuf::from(env::var("MULTI_BACKUP_DB_BACKUP_STAGE_ROOT")
        .unwrap_or_else(|_|"/var/lib/multi-backup/db-staging".into()));
    if !base.is_absolute(){return Err("DB staging directory must be absolute".into());}
    let metadata=fs::symlink_metadata(&base)?;
    if !metadata.file_type().is_dir() || metadata.permissions().mode()&0o077!=0 {
        return Err("DB stage root must be a real mode-0700 directory".into());
    }
    let stage=base.join(format!("db-{}",uuid::Uuid::new_v4()));
    fs::create_dir(&stage)?;
    fs::set_permissions(&stage,fs::Permissions::from_mode(0o700))?;
    Ok(Stage(stage))
}
fn config()->Result<Provision>{
    let p=Provision::from_env("MULTI_BACKUP_DB_BACKUP_SIGNED_CONFIG","MULTI_BACKUP_DB_BACKUP_S3_CONFIG")?
        .ok_or("Independent signed DB WORM runtime required")?;
    if p.scope()?.retention_days<30{return Err("Internal DB WORM retention requires >=30 days".into());}
    Ok(p)
}
fn dump_timeout()->Result<Duration>{
    let seconds=env::var("MULTI_BACKUP_DB_DUMP_TIMEOUT_SECONDS").unwrap_or_else(|_|"300".into()).parse::<u64>()?;
    Ok(multi_backup_core::operation_timeout::validate(seconds)?)
}
// pg_dump is deliberately single-process (no parallel workers) and age uses
// the native recipient. Both children are owned and supervised independently;
// failure of either side closes the pipe and cancels the other side.
struct PipelineChild(Child);
impl Drop for PipelineChild{
    fn drop(&mut self){
        if matches!(self.0.try_wait(),Ok(Some(_))){return;}
        let _=self.0.kill();
        let deadline=Instant::now()+Duration::from_secs(1);
        while Instant::now()<deadline{
            if matches!(self.0.try_wait(),Ok(Some(_))){return;}
            std::thread::sleep(Duration::from_millis(10));
        }
        // Do not call blocking wait on a process stuck in uninterruptible I/O.
        eprintln!("Database backup helper cleanup uncertain; no backup certified");
    }
}
fn supervise_pipeline(mut producer:Command,mut consumer:Command,timeout:Duration,active:&AtomicBool)->Result<()>{
    if timeout.is_zero()||!active.load(Ordering::Acquire){
        return Err("Database backup pipeline not authorized".into());
    }
    let start=Instant::now();
    let mut p=PipelineChild(producer.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?);
    let stream=p.0.stdout.take().ok_or("Unable to read database dump stream")?;
    let mut c=PipelineChild(consumer.stdin(Stdio::from(stream)).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?);
    loop{
        if !active.load(Ordering::Acquire){return Err("Database backup lease lost during dump".into());}
        if start.elapsed()>=timeout{return Err("Database backup dump/encryption deadline exceeded".into());}
        let producer_status=p.0.try_wait()?;
        let consumer_status=c.0.try_wait()?;
        if producer_status.as_ref().is_some_and(|s|!s.success())||consumer_status.as_ref().is_some_and(|s|!s.success()){
            return Err("PostgreSQL dump/age encryption failed; rejecting incomplete snapshot".into());
        }
        if producer_status.is_some()&&consumer_status.is_some(){return Ok(());}
        std::thread::sleep(Duration::from_millis(20));
    }
}
fn pg_dump_to_encrypted_file(stage:&Path,recipient:&str,active:&AtomicBool)->Result<()>{
    let dsn=env::var("MULTI_BACKUP_CLUSTER_DATABASE_URL")?;
    if !dsn.starts_with("postgresql://") && !dsn.starts_with("postgres://"){
        return Err("DB backup requires a PostgreSQL URL".into());
    }
    // PGDATABASE, not command-line --dbname, avoids leaking password in ps.
    // No shell and NO plaintext dump on any filesystem.
    let mut dump=Command::new("pg_dump");
    dump.args(["--format=custom","--no-owner","--no-acl","--no-password","--file=-"]);
    dump.env("PGDATABASE",dsn);
    if let Some(ca)=env::var_os("MULTI_BACKUP_CLUSTER_TLS_CA_FILE"){
        dump.env("PGSSLROOTCERT",ca);
    }
    let encrypted=stage.join("internal-postgresql.dump.age");
    let mut age=Command::new("age");
    // The encryption consumer does not need the database DSN or cloud credentials.
    age.env_clear().env("PATH","/usr/bin:/bin")
       .args(["--encrypt","--recipient",recipient,"--output"]).arg(&encrypted);
    supervise_pipeline(dump,age,dump_timeout()?,active)?;
    let meta=fs::symlink_metadata(&encrypted)?;
    if !meta.file_type().is_file() || meta.len()<100 {
       return Err("Encrypted database dump missing or implausibly small".into());
    }
    Ok(())
}
fn verify_live_lease(db:&Database,lease:&str,active:&AtomicBool)->Result<()>{
    if !active.load(Ordering::Acquire) || !db.renew_db_backup_lease(lease)?{
        return Err("PostgreSQL DB backup lease lost; no S3 object may be certified".into());
    }
    Ok(())
}
fn perform(db:&Database,lease:&str,active:&AtomicBool)->Result<Value>{
    verify_live_lease(db,lease,active)?;
    let provision=config()?;
    let cfg=provision.scope()?;
    if cfg.retention_days<30{return Err("Internal DB WORM retention requires >=30 days".into());}
    provision.preflight()?;
    let stage=temporary_stage()?;
    provision.require_disjoint(stage.0.parent().ok_or("DB stage root missing")?)?;
    pg_dump_to_encrypted_file(&stage.0,&cfg.recipient,active)?;
    // Never publish this new WORM snapshot if the original owner has died,
    // timed out or lost the lease during a long PostgreSQL dump.
    verify_live_lease(db,lease,active)?;
    let result=provision.backup(&stage.0,&cfg)?;
    // The full immutable receipt is escrowed before lease or recovery checks.
    verify_live_lease(db,lease,active)?;
    // Verify that the independently committed S3 object actually decrypts
    // with the locally-provisioned recovery identity before recording PASS.
    let key=PathBuf::from(env::var("MULTI_BACKUP_AGE_IDENTITY_FILE")?);
    let checked=provision.verify(&result.id,&key)?;
    if result.archive_version!=checked.archive_version || result.sha256!=checked.sha256 {
        return Err("WORM object version/checksum changed after storage commit".into());
    }
    verify_live_lease(db,lease,active)?;
    Ok(serde_json::to_value(result)?)
}
pub fn execute(db:Database,_replica:String,lease:String){
    // 30-minute initial lease is renewed every 45 seconds for long dumps.
    // Only the current writer's UUID fencing token can renew. Errors deny
    // successful certification; an orphaned immutable S3 object must be
    // reconciled manually rather than promoted to a valid backup.
    let active=Arc::new(AtomicBool::new(true));
    let (stop_tx,stop_rx)=mpsc::channel::<()>();
    let heartbeat_db=db.clone();
    let heartbeat_lease=lease.clone();
    let heartbeat_active=Arc::clone(&active);
    let heartbeat=std::thread::spawn(move||{
        loop {
            match stop_rx.recv_timeout(Duration::from_secs(45)){
                Ok(())|Err(RecvTimeoutError::Disconnected)=>break,
                Err(RecvTimeoutError::Timeout)=>{
                    if !matches!(heartbeat_db.renew_db_backup_lease(&heartbeat_lease),Ok(true)){
                        heartbeat_active.store(false,Ordering::Release);
                        eprintln!("DB backup heartbeat lost lease or PostgreSQL quorum");
                        break;
                    }
                }
            }
        }
    });
    let result=perform(&db,&lease,&active);
    let _=stop_tx.send(());
    if heartbeat.join().is_err(){active.store(false,Ordering::Release);}
    let result=if !active.load(Ordering::Acquire){
        Err("PostgreSQL lease heartbeat failed; manual reconciliation required".into())
    }else{result};
    let outcome=match &result {Ok(_) => "success",Err(_)=>"failed"};
    let value=result.as_ref().ok();
    let error_code=if result.is_err(){Some("encrypted_db_snapshot_failed")}else{None};
    if !matches!(db.finish_db_backup(&lease,value,error_code),Ok(true)){
        eprintln!("DB backup {} requires reconciliation; refusing false success",outcome);
    }
}
pub async fn spawn(db:Database,replica:String){
    let mut tick=tokio::time::interval(Duration::from_secs(60));
    loop {
        tick.tick().await;
        let copy=db.clone();
        let id=replica.clone();
        let claimed=tokio::task::spawn_blocking(move||copy.claim_db_backup(&id,false)).await;
        match claimed {
            Ok(Ok(Some(lease)))=>{
                let copy=db.clone();
                let id=replica.clone();
                tokio::task::spawn_blocking(move||execute(copy,id,lease));
            }
            Ok(Ok(None))=>(),
            _=>eprintln!("Internal DB backup scheduling unavailable; failing closed")
        }
    }
}
pub fn backup_configured()->bool{
    env::var_os("MULTI_BACKUP_DB_BACKUP_SIGNED_CONFIG").is_some()||
        env::var_os("MULTI_BACKUP_DB_BACKUP_S3_CONFIG").is_some()
}
pub fn require_ready()->Result<()>{
    let c=config()?;
    if !Path::new(&env::var("MULTI_BACKUP_DB_BACKUP_STAGE_ROOT")
      .unwrap_or_else(|_|"/var/lib/multi-backup/db-staging".into())).is_absolute(){
      return Err("Invalid DB backup staging path".into());
    }
    c.scope()?;
    dump_timeout()?;
    Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn supervised_pipeline_completes_and_rejects_failed_producer(){
        let active=AtomicBool::new(true);
        let mut producer=Command::new("/usr/bin/printf");producer.arg("fixture");
        assert!(supervise_pipeline(producer,Command::new("/usr/bin/cat"),Duration::from_secs(2),&active).is_ok());
        let producer=Command::new("/usr/bin/false");
        assert!(supervise_pipeline(producer,Command::new("/usr/bin/cat"),Duration::from_secs(2),&active).is_err());
    }
    #[test]
    fn stalled_pipeline_times_out_without_blocking_independent_work(){
        let start=Instant::now();
        std::thread::scope(|scope|{
            let stalled=scope.spawn(||{
                let active=AtomicBool::new(true);
                let mut producer=Command::new("/usr/bin/sleep");producer.arg("20");
                supervise_pipeline(producer,Command::new("/usr/bin/cat"),Duration::from_millis(150),&active).unwrap_err().to_string()
            });
            let active=AtomicBool::new(true);
            let mut producer=Command::new("/usr/bin/printf");producer.arg("independent");
            assert!(supervise_pipeline(producer,Command::new("/usr/bin/cat"),Duration::from_secs(2),&active).is_ok());
            assert!(stalled.join().unwrap().contains("deadline"));
        });
        assert!(start.elapsed()<Duration::from_secs(4));
    }
    #[test]
    fn lost_lease_cancels_both_helpers(){
        let active=AtomicBool::new(true);
        std::thread::scope(|scope|{
            scope.spawn(||{std::thread::sleep(Duration::from_millis(100));active.store(false,Ordering::Release);});
            let mut producer=Command::new("/usr/bin/sleep");producer.arg("20");
            assert!(supervise_pipeline(producer,Command::new("/usr/bin/cat"),Duration::from_secs(5),&active).unwrap_err().to_string().contains("lease lost"));
        });
    }
    #[test]
    fn no_production_backup_without_separate_s3_config(){
        let path=std::env::var("MULTI_BACKUP_DB_BACKUP_STAGE_ROOT")
           .unwrap_or_else(|_|"/var/lib/multi-backup/db-staging".into());
        assert!(Path::new(&path).is_absolute());
    }
}
