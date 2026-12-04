//! Candidate retirement eligibility and reader leases. NO physical deletion.
//! All production reads must eventually be mediated by these leases and
//! independently authenticated scope; reliable clock/fencing, storage
//! immutability and retention enforcement are prerequisites for any GC.
//! Existing out-of-band readers cannot be detected by these tables.
use super::{Authority,Res};
use postgres::{Client,Transaction};
use uuid::Uuid;
pub const SCHEMA:&str=r#"
CREATE TABLE IF NOT EXISTS mb_vault_reader_grants(
 vault text NOT NULL,stripe text NOT NULL,cluster_epoch bigint NOT NULL CHECK(cluster_epoch>0),
 principal text NOT NULL,enabled boolean NOT NULL,PRIMARY KEY(vault,stripe,cluster_epoch,principal)
);
CREATE TABLE IF NOT EXISTS mb_vault_reader_leases(
 token text PRIMARY KEY CHECK(length(token)=36),vault text NOT NULL,stripe text NOT NULL,generation bigint NOT NULL,
 cluster_epoch bigint NOT NULL CHECK(cluster_epoch>0),principal text NOT NULL,
 expires_at timestamptz NOT NULL,released boolean NOT NULL DEFAULT false,
 FOREIGN KEY(vault,stripe,generation) REFERENCES mb_vault_generations(vault,stripe,generation)
);
ALTER TABLE mb_vault_reader_leases ADD COLUMN IF NOT EXISTS released boolean NOT NULL DEFAULT false;
CREATE INDEX IF NOT EXISTS mb_vault_lease_generation ON mb_vault_reader_leases(vault,stripe,generation,expires_at);
CREATE TABLE IF NOT EXISTS mb_vault_retention(
 vault text NOT NULL,stripe text NOT NULL,generation bigint NOT NULL,not_before timestamptz NOT NULL,
 legal_hold boolean NOT NULL,PRIMARY KEY(vault,stripe,generation),
 FOREIGN KEY(vault,stripe,generation) REFERENCES mb_vault_generations(vault,stripe,generation)
);
CREATE TABLE IF NOT EXISTS mb_vault_retirement_candidates(
 vault text NOT NULL,stripe text NOT NULL,generation bigint NOT NULL,
 observed_head bigint NOT NULL CHECK(observed_head>generation),cluster_epoch bigint NOT NULL CHECK(cluster_epoch>0),
 controller text NOT NULL,observed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 PRIMARY KEY(vault,stripe,generation),
 FOREIGN KEY(vault,stripe,generation) REFERENCES mb_vault_generations(vault,stripe,generation)
);
"#;
#[derive(Clone,Copy)]
pub struct Reader<'a>{pub cluster:&'a str,pub epoch:i64,pub principal:&'a str}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Lease{pub token:Uuid,pub generation:i64,pub expires_unix:i64}
fn start(db:&mut Client)->Res<Transaction<'_>>{
 let mut tx=db.transaction()?;
 tx.batch_execute("SET LOCAL synchronous_commit='remote_apply'; SET LOCAL statement_timeout='30s'; SET LOCAL lock_timeout='10s'")?;
 Ok(tx)
}
fn authority(tx:&mut Transaction<'_>,cluster:&str,epoch:i64,controller:Option<&str>)->Res<i32>{
 if epoch<=0||cluster.is_empty(){return Err("Current authenticated authority required".into());}
 let ctl=tx.query_one("SELECT cluster_id,cluster_epoch,controller,sync_required,enabled FROM mb_vault_repair_authority WHERE singleton FOR SHARE",&[])?;
 if ctl.get::<_,String>(0)!=cluster||ctl.get::<_,i64>(1)!=epoch||!ctl.get::<_,bool>(4)||
    controller.is_some_and(|c|c!=ctl.get::<_,String>(2)){return Err("Current authority required".into());}
 let required:i32=ctl.get(3);
 let pg=tx.query_one("SELECT pg_is_in_recovery(),current_setting('synchronous_standby_names'),
    (SELECT count(DISTINCT NULLIF(application_name,'')) FROM pg_stat_replication r JOIN pg_stat_ssl s USING(pid) WHERE r.state='streaming' AND s.ssl AND r.sync_state IN ('sync','quorum'))",&[])?;
 if pg.get::<_,bool>(0)||pg.get::<_,String>(1).trim().is_empty()||pg.get::<_,i64>(2)<i64::from(required){
    return Err("Synchronous lease protection unavailable".into());
 }
 Ok(required)
}
fn reader_grant(tx:&mut Transaction<'_>,r:Reader<'_>,vault:&str,stripe:&str)->Res<()>{
 if r.principal.is_empty()||r.principal.len()>128{return Err("Authenticated principal required".into());}
 let row=tx.query_opt("SELECT enabled FROM mb_vault_reader_grants WHERE vault=$1 AND stripe=$2 AND cluster_epoch=$3 AND principal=$4 FOR SHARE",
    &[&vault,&stripe,&r.epoch,&r.principal])?.ok_or("Exact reader grant required")?;
 if !row.get::<_,bool>(0){return Err("Reader grant revoked".into());}Ok(())
}
fn ttl(seconds:i32)->Res<()>{
 if !(1..=300).contains(&seconds){return Err("Reader lease must be 1..300 seconds".into());}Ok(())
}
/// New leases bind only the authoritative current head. Head lock serializes
/// acquisition with repair activation and retirement observation.
pub fn acquire(db:&mut Client,r:Reader<'_>,vault:&str,stripe:&str,seconds:i32)->Res<Lease>{
 ttl(seconds)?;let mut tx=start(db)?;let required=authority(&mut tx,r.cluster,r.epoch,None)?;
 reader_grant(&mut tx,r,vault,stripe)?;
 let generation:i64=tx.query_one("SELECT generation FROM mb_vault_heads WHERE vault=$1 AND stripe=$2 FOR SHARE",&[&vault,&stripe])?.get(0);
 let token=Uuid::new_v4();let token_text=token.to_string();
 let expires_unix:i64=tx.query_one("INSERT INTO mb_vault_reader_leases(token,vault,stripe,generation,cluster_epoch,principal,expires_at)
 VALUES($1,$2,$3,$4,$5,$6,clock_timestamp()+make_interval(secs=>$7::integer))
 RETURNING floor(extract(epoch FROM expires_at))::bigint",&[&token_text,&vault,&stripe,&generation,&r.epoch,&r.principal,&seconds])?.get(0);
 tx.commit()?;super::super::reconcile::confirm_replay(db,required)?;
 let lease=authorize_read(db,r,vault,stripe,token,generation)?;
 if lease.expires_unix!=expires_unix{return Err("Lease changed before acquisition acknowledgement".into());}Ok(lease)
}
/// Renew only the original unexpired lease with exact principal and epoch.
 /// Existing old-generation readers may finish; no expired lease can revive.
pub fn renew(db:&mut Client,r:Reader<'_>,vault:&str,stripe:&str,token:Uuid,seconds:i32)->Res<Lease>{
 ttl(seconds)?;let token_text=token.to_string();let mut tx=start(db)?;let required=authority(&mut tx,r.cluster,r.epoch,None)?;
 reader_grant(&mut tx,r,vault,stripe)?;
 tx.query_one("SELECT generation FROM mb_vault_heads WHERE vault=$1 AND stripe=$2 FOR SHARE",&[&vault,&stripe])?;
 let row=tx.query_opt("UPDATE mb_vault_reader_leases l SET expires_at=clock_timestamp()+make_interval(secs=>$1::integer)
 WHERE token=$2 AND vault=$3 AND stripe=$4 AND cluster_epoch=$5 AND principal=$6 AND NOT released AND expires_at>clock_timestamp()
 AND NOT EXISTS(SELECT 1 FROM mb_vault_retirement_candidates c WHERE c.vault=l.vault AND c.stripe=l.stripe AND c.generation=l.generation)
 RETURNING generation,floor(extract(epoch FROM expires_at))::bigint",
 &[&seconds,&token_text,&vault,&stripe,&r.epoch,&r.principal])?.ok_or("Lease expired, retired or not owned")?;
 let lease=Lease{token,generation:row.get(0),expires_unix:row.get(1)};
 tx.commit()?;super::super::reconcile::confirm_replay(db,required)?;
 let current=authorize_read(db,r,vault,stripe,token,lease.generation)?;
 if current!=lease{return Err("Lease changed before renewal acknowledgement".into());}Ok(current)
}
/// Check an exact owned lease immediately before an individual bounded read.
/// This is a point-in-time admission check, not a fencing token, and does
/// not guarantee that authority/lease remains live during remote I/O.
/// Callers must bound I/O by the remaining lease, recheck between reads,
/// and discard results on loss of authority. No public route is enabled.
pub fn authorize_read(db:&mut Client,r:Reader<'_>,vault:&str,stripe:&str,token:Uuid,generation:i64)->Res<Lease>{
 if generation<=0{return Err("Invalid generation".into());}
 let mut tx=start(db)?;authority(&mut tx,r.cluster,r.epoch,None)?;
 reader_grant(&mut tx,r,vault,stripe)?;
 tx.query_one("SELECT generation FROM mb_vault_heads WHERE vault=$1 AND stripe=$2 FOR SHARE",&[&vault,&stripe])?;
 let token_text=token.to_string();
 let row=tx.query_opt("SELECT floor(extract(epoch FROM expires_at))::bigint FROM mb_vault_reader_leases l
 WHERE token=$1 AND vault=$2 AND stripe=$3 AND generation=$4 AND cluster_epoch=$5 AND principal=$6
 AND NOT released AND expires_at>clock_timestamp() AND floor(extract(epoch FROM expires_at))>floor(extract(epoch FROM clock_timestamp()))
 AND NOT EXISTS(SELECT 1 FROM mb_vault_retirement_candidates c WHERE c.vault=l.vault AND c.stripe=l.stripe AND c.generation=l.generation)
 FOR SHARE",&[&token_text,&vault,&stripe,&generation,&r.epoch,&r.principal])?.ok_or("Live exact owned reader lease required")?;
 let expires_unix=row.get(0);tx.commit()?;Ok(Lease{token,generation,expires_unix})
}
/// Local immutable shard read guarded by exact lease, authoritative signed
/// manifest and trusted key. Recheck admission and manifest after the actual
/// disk read; bytes never leave this function on revocation, expiry or error.
/// This is not a distributed fence or a remote HTTP route; storage must be
/// independently trusted and immutable. No physical deletion is permitted.
pub fn read_local(db:&mut Client,r:Reader<'_>,vault:&str,stripe:&str,token:Uuid,generation:i64,
    slot:usize,key_id:&str,key:&[u8;32],store:&multi_backup_core::cluster_vault::storage::Store)->Res<Vec<u8>>{
 use multi_backup_core::cluster_vault::{SignedManifest,storage::expected_receipt};
 use sha2::{Digest,Sha256};
 use std::time::{Duration,Instant};
 if key_id.is_empty()||key_id.len()>128{return Err("Exact trusted key identity required".into());}
 let lease=authorize_read(db,r,vault,stripe,token,generation)?;
 let row=db.query_one("SELECT manifest,key_id FROM mb_vault_generations WHERE vault=$1 AND stripe=$2 AND generation=$3",&[&vault,&stripe,&generation])?;
 let raw:serde_json::Value=row.get(0);
 if row.get::<_,String>(1)!=key_id{return Err("Authoritative key identity mismatch".into());}
 let manifest:SignedManifest=serde_json::from_value(raw.clone())?;
 let epoch=u64::try_from(generation)?;
 let expected=expected_receipt(&manifest,vault,stripe,epoch,slot,key)?;
 if expected.bytes>16*1024*1024{return Err("Shard read exceeds bounded scope".into());}
 let remaining:i64=db.query_one("SELECT $1::bigint-floor(extract(epoch FROM clock_timestamp()))::bigint",&[&lease.expires_unix])?.get(0);
 if remaining<=1{return Err("Insufficient remaining reader lease".into());}
 let deadline=Duration::from_secs(u64::try_from(remaining-1)?.min(30));let started=Instant::now();
 let data=store.read(&manifest,vault,stripe,epoch,slot,key)?;
 if started.elapsed()>=deadline||data.len()!=expected.bytes||hex::encode(Sha256::digest(&data))!=expected.sha256{
    return Err("Local shard deadline or integrity check failed".into());
 }
 let current=authorize_read(db,r,vault,stripe,token,generation)?;
 let row=db.query_one("SELECT manifest,key_id FROM mb_vault_generations WHERE vault=$1 AND stripe=$2 AND generation=$3",&[&vault,&stripe,&generation])?;
 if current!=lease||row.get::<_,serde_json::Value>(0)!=raw||row.get::<_,String>(1)!=key_id||started.elapsed()>=deadline{
    return Err("Lease or authoritative manifest changed during local read".into());
 }
 Ok(data)
}
/// Explicit owner release, idempotent and durable; retain the row rather
/// than deleting audit-relevant state. An expired/released lease cannot
/// be renewed. Revoked or old-epoch owners cannot shorten retention; the
/// lease instead expires naturally. No physical object deletion.
pub fn release(db:&mut Client,r:Reader<'_>,vault:&str,stripe:&str,token:Uuid,generation:i64)->Res<()>{
 if generation<=0{return Err("Invalid generation".into());}
 let mut tx=start(db)?;let required=authority(&mut tx,r.cluster,r.epoch,None)?;
 reader_grant(&mut tx,r,vault,stripe)?;
 tx.query_one("SELECT generation FROM mb_vault_heads WHERE vault=$1 AND stripe=$2 FOR SHARE",&[&vault,&stripe])?;
 let token_text=token.to_string();
 let changed=tx.execute("UPDATE mb_vault_reader_leases SET released=true,expires_at=LEAST(expires_at,clock_timestamp())
 WHERE token=$1 AND vault=$2 AND stripe=$3 AND generation=$4 AND cluster_epoch=$5 AND principal=$6",
 &[&token_text,&vault,&stripe,&generation,&r.epoch,&r.principal])?;
 if changed!=1{return Err("Exact owned reader lease required".into());}
 tx.commit()?;super::super::reconcile::confirm_replay(db,required)?;
 // A committed release is irreversible even if acknowledgement fails.
 let mut check=start(db)?;
 if authority(&mut check,r.cluster,r.epoch,None)?!=required{return Err("Lease authority changed before release acknowledgement".into());}
 reader_grant(&mut check,r,vault,stripe)?;
 let row=check.query_one("SELECT released FROM mb_vault_reader_leases WHERE token=$1 AND vault=$2 AND stripe=$3 AND generation=$4 AND cluster_epoch=$5 AND principal=$6 FOR SHARE",
 &[&token_text,&vault,&stripe,&generation,&r.epoch,&r.principal])?;
 if !row.get::<_,bool>(0){return Err("Release not durable".into());}
 check.commit()?;Ok(())
}
/// Observation is only a durable candidate for later GC. It is not a
/// deletion permit: retention/legal hold may change and must be checked
/// again under a separate future destructive-operation protocol.
pub fn observe_retirement(db:&mut Client,a:Authority<'_>,vault:&str,stripe:&str,generation:i64)->Res<bool>{
 if generation<=0{return Err("Invalid generation".into());}
 let mut tx=start(db)?;let required=authority(&mut tx,a.cluster,a.epoch,Some(a.controller))?;
 let grant=tx.query_opt("SELECT enabled FROM mb_vault_repair_grants WHERE vault=$1 AND stripe=$2 AND cluster_epoch=$3 AND controller=$4 FOR SHARE",
    &[&vault,&stripe,&a.epoch,&a.controller])?.ok_or("Exact repair grant required")?;
 if !grant.get::<_,bool>(0){return Err("Repair grant revoked".into());}
 let head:i64=tx.query_one("SELECT generation FROM mb_vault_heads WHERE vault=$1 AND stripe=$2 FOR UPDATE",&[&vault,&stripe])?.get(0);
 if head<=generation{return Err("Current or future generation cannot retire".into());}
 let policy=tx.query_opt("SELECT legal_hold,not_before<=clock_timestamp() FROM mb_vault_retention
 WHERE vault=$1 AND stripe=$2 AND generation=$3 FOR SHARE",&[&vault,&stripe,&generation])?.ok_or("Explicit retention policy required")?;
 if policy.get::<_,bool>(0)||!policy.get::<_,bool>(1){return Err("Retention or legal hold blocks retirement".into());}
 let active:i64=tx.query_one("SELECT count(*) FROM mb_vault_reader_leases WHERE vault=$1 AND stripe=$2 AND generation=$3 AND NOT released AND expires_at>clock_timestamp()",
    &[&vault,&stripe,&generation])?.get(0);
 if active!=0{return Err("Active reader lease blocks retirement".into());}
 let changed=tx.execute("INSERT INTO mb_vault_retirement_candidates(vault,stripe,generation,observed_head,cluster_epoch,controller)
 VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT(vault,stripe,generation) DO NOTHING",&[&vault,&stripe,&generation,&head,&a.epoch,&a.controller])?;
 tx.commit()?;super::super::reconcile::confirm_replay(db,required)?;
 revalidate_retirement(db,a,vault,stripe,generation)?;
 Ok(changed==1)
}
/// Read-only eligibility revalidation. A historical candidate is not a
/// deletion token; current head, grant, hold and lease state must still match.
pub fn revalidate_retirement(db:&mut Client,a:Authority<'_>,vault:&str,stripe:&str,generation:i64)->Res<()>{
 if generation<=0{return Err("Invalid generation".into());}
 let mut tx=start(db)?;authority(&mut tx,a.cluster,a.epoch,Some(a.controller))?;
 let grant=tx.query_one("SELECT enabled FROM mb_vault_repair_grants WHERE vault=$1 AND stripe=$2 AND cluster_epoch=$3 AND controller=$4 FOR SHARE",
 &[&vault,&stripe,&a.epoch,&a.controller])?;
 if !grant.get::<_,bool>(0){return Err("Repair grant revoked".into());}
 let head:i64=tx.query_one("SELECT generation FROM mb_vault_heads WHERE vault=$1 AND stripe=$2 FOR SHARE",&[&vault,&stripe])?.get(0);
 let observation=tx.query_one("SELECT observed_head,cluster_epoch,controller FROM mb_vault_retirement_candidates WHERE vault=$1 AND stripe=$2 AND generation=$3 FOR SHARE",&[&vault,&stripe,&generation])?;
 if head<=generation||observation.get::<_,i64>(0)!=head||observation.get::<_,i64>(1)!=a.epoch||observation.get::<_,String>(2)!=a.controller{
  return Err("Retirement observation no longer matches current authority/head".into());
 }
 let policy=tx.query_one("SELECT legal_hold,not_before<=clock_timestamp() FROM mb_vault_retention WHERE vault=$1 AND stripe=$2 AND generation=$3 FOR SHARE",&[&vault,&stripe,&generation])?;
 if policy.get::<_,bool>(0)||!policy.get::<_,bool>(1){return Err("Retention or legal hold blocks retirement".into());}
 let active:i64=tx.query_one("SELECT count(*) FROM mb_vault_reader_leases WHERE vault=$1 AND stripe=$2 AND generation=$3 AND NOT released AND expires_at>clock_timestamp()",&[&vault,&stripe,&generation])?.get(0);
 if active!=0{return Err("Active reader lease blocks retirement".into());}
 tx.commit()?;Ok(())
}
