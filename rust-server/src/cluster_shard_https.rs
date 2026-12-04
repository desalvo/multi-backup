//! Candidate shard route, separate from heartbeat/outbox work budgets.
 //! Caller must provide fenced catalog authority, trusted manifest/key and
 //! local store. A disk write may survive a failed PG commit; exact retry
 //! is safe, but orphan collection requires a later authoritative protocol.
use super::{VerifiedPeer,Res};
use axum::{body::{Body,to_bytes},extract::{State,Request},http::StatusCode,response::{IntoResponse,Response},routing::post,Router};
use multi_backup_core::cluster_transport::{Channel,PeerEnvelope,PeerTrust,shard_wire::{Command,Operation,MAX_WIRE}};
use postgres::Client;
use std::{sync::Arc,time::Duration};
use tokio::sync::Semaphore;
pub const SCHEMA:&str=r#"
CREATE TABLE IF NOT EXISTS mb_shard_grants(
 sender text NOT NULL REFERENCES mb_peer_enrolled(node),recipient text NOT NULL REFERENCES mb_peer_enrolled(node),
 cluster_epoch bigint NOT NULL CHECK(cluster_epoch>0),vault text NOT NULL,stripe text NOT NULL,
 vault_epoch bigint NOT NULL CHECK(vault_epoch>0),slot integer NOT NULL CHECK(slot BETWEEN 0 AND 11),
 storage_id text NOT NULL,bytes bigint NOT NULL CHECK(bytes BETWEEN 1 AND 16777216),
 sha256 text NOT NULL CHECK(length(sha256)=64),can_read boolean NOT NULL,can_publish boolean NOT NULL,
 PRIMARY KEY(sender,recipient,cluster_epoch,vault,stripe,vault_epoch,slot,storage_id)
);
CREATE TABLE IF NOT EXISTS mb_shard_wire_cursor(
 sender text NOT NULL,recipient text NOT NULL,epoch bigint NOT NULL CHECK(epoch>0),
 sequence bigint NOT NULL CHECK(sequence>0),PRIMARY KEY(sender,recipient,epoch),CHECK(sender<>recipient)
);
"#;
/// Wire identity, current exact operation grant and durable monotonic cursor
/// are locked in one transaction. The independent broker must check manifest
/// authority and persist/read actual bytes before this function can ACK.
pub fn receive<F>(db:&mut Client,local:&str,cert:&str,e:&PeerEnvelope,body:&[u8],broker:F)->Res<Vec<u8>>
where F:FnOnce(&Command,&[u8])->Res<Vec<u8>>{
 let (command,data)=Command::decode(body)?;let r=&command.expected;
 let mut tx=db.transaction()?;
 tx.batch_execute("SET LOCAL synchronous_commit='remote_apply'; SET LOCAL statement_timeout='30s'; SET LOCAL lock_timeout='10s'")?;
 let required=admit(&mut tx,local,cert,e,body,r,command.op)?;
 let epoch=i64::try_from(e.epoch)?;
 let changed=tx.execute("INSERT INTO mb_shard_wire_cursor(sender,recipient,epoch,sequence) VALUES($1,$2,$3,$4)
    ON CONFLICT(sender,recipient,epoch) DO UPDATE SET sequence=EXCLUDED.sequence WHERE mb_shard_wire_cursor.sequence<EXCLUDED.sequence",
    &[&e.sender,&local,&epoch,&i64::try_from(e.sequence)?])?;
 if changed!=1{return Err("Shard wire replay".into());}
 let response=broker(&command,data)?;
 command.verify_response(&response)?;
 tx.commit()?;
 super::super::reconcile::confirm_replay(db,required)?;
 Ok(response)
}
fn admit(tx:&mut postgres::Transaction<'_>,local:&str,cert:&str,e:&PeerEnvelope,body:&[u8],r:&multi_backup_core::cluster_vault::storage::Receipt,operation:Operation)->Res<i32>{
 let ctl=tx.query_one("SELECT cluster_id,epoch,sync_required FROM mb_peer_control WHERE singleton FOR SHARE",&[])?;
 let cluster:String=ctl.get(0);let epoch:i64=ctl.get(1);let required:i32=ctl.get(2);
 let status=tx.query_one("SELECT pg_is_in_recovery(),current_setting('synchronous_standby_names'),
    (SELECT count(DISTINCT NULLIF(application_name,'')) FROM pg_stat_replication r JOIN pg_stat_ssl s USING(pid) WHERE r.state='streaming' AND s.ssl AND r.sync_state IN ('sync','quorum'))",&[])?;
 if status.get::<_,bool>(0)||status.get::<_,String>(1).trim().is_empty()||status.get::<_,i64>(2)<i64::from(required){
    return Err("Synchronous shard admission unavailable".into());
 }
 let rows=tx.query("SELECT node,boot_id,epoch,public_key,cert_sha256,admitted FROM mb_peer_enrolled WHERE node IN ($1,$2) ORDER BY node FOR SHARE",&[&e.sender,&local])?;
 if rows.len()!=2||rows.iter().any(|r|!r.get::<_,bool>(5)||r.get::<_,i64>(2)!=epoch){return Err("Peer not enrolled".into());}
 let row=rows.iter().find(|r|r.get::<_,String>(0)==e.sender).ok_or("Unknown sender")?;
 let public_key:[u8;32]=row.get::<_,Vec<u8>>(3).try_into().map_err(|_|"Invalid enrolled peer key")?;
 let boot:String=row.get(1);let pin:String=row.get(4);
 let now:i64=tx.query_one("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint",&[])?.get(0);
 let trust=PeerTrust{cluster:&cluster,sender:&e.sender,recipient:local,boot_id:&boot,epoch:u64::try_from(epoch)?,
    public_key:&public_key,certificate_sha256:&pin};
 e.verify(&trust,cert,Channel::VaultShard,body,u64::try_from(now)?)?;
 let grant=tx.query_opt("SELECT bytes,sha256,can_read,can_publish FROM mb_shard_grants
    WHERE sender=$1 AND recipient=$2 AND cluster_epoch=$3 AND vault=$4 AND stripe=$5 AND vault_epoch=$6 AND slot=$7 AND storage_id=$8 FOR SHARE",
    &[&e.sender,&local,&epoch,&r.vault,&r.stripe,&i64::try_from(r.epoch)?,&i32::try_from(r.slot)?,&r.storage_id])?.ok_or("Exact shard grant required")?;
 let allowed=match operation{Operation::Read=>grant.get::<_,bool>(2),Operation::Publish=>grant.get::<_,bool>(3)};
 if !allowed||grant.get::<_,i64>(0)!=i64::try_from(r.bytes)?||grant.get::<_,String>(1)!=r.sha256{return Err("Shard grant mismatch".into());}
 Ok(required)
}

/// Dedicated read-only route bound to the exact peer's reader grant and
/// lease. Old experimental unleased route is not used as fallback.
/// Broker receives only preprovisioned key/store; no path or key from wire.
pub fn receive_leased(db:&mut Client,local:&str,cert:&str,e:&PeerEnvelope,body:&[u8],key_id:&str,key:&[u8;32],store:&multi_backup_core::cluster_vault::storage::Store)->Res<Vec<u8>>{
 use multi_backup_core::cluster_transport::shard_wire::LeasedRead;
 use multi_backup_core::cluster_vault::{SignedManifest,storage::expected_receipt};
 use super::super::vault_catalog::retention::{self,Reader};
 let request=LeasedRead::decode(body)?;let r=&request.expected;
 let token=uuid::Uuid::parse_str(&request.lease)?;
 let epoch=i64::try_from(e.epoch)?;let generation=i64::try_from(r.epoch)?;
 let principal=format!("peer:{}",e.sender);let reader=Reader{cluster:&e.cluster,epoch,principal:&principal};
 let verify_manifest=|db:&mut Client|->Res<()>{
    let row=db.query_one("SELECT manifest,key_id FROM mb_vault_generations WHERE vault=$1 AND stripe=$2 AND generation=$3",&[&r.vault,&r.stripe,&generation])?;
    if row.get::<_,String>(1)!=key_id{return Err("Exact trusted key identity required".into());}
    let manifest:SignedManifest=serde_json::from_value(row.get(0))?;
    if expected_receipt(&manifest,&r.vault,&r.stripe,r.epoch,r.slot,key)?!=*r||
       manifest.manifest.shards[r.slot].target.node_id!=local{return Err("Authoritative shard target mismatch".into());}
    Ok(())
 };
 let started=std::time::Instant::now();
 let mut tx=db.transaction()?;
 tx.batch_execute("SET LOCAL synchronous_commit='remote_apply'; SET LOCAL statement_timeout='30s'; SET LOCAL lock_timeout='10s'")?;
 let required=admit(&mut tx,local,cert,e,body,r,Operation::Read)?;
 let changed=tx.execute("INSERT INTO mb_shard_wire_cursor(sender,recipient,epoch,sequence) VALUES($1,$2,$3,$4)
 ON CONFLICT(sender,recipient,epoch) DO UPDATE SET sequence=EXCLUDED.sequence WHERE mb_shard_wire_cursor.sequence<EXCLUDED.sequence",
 &[&e.sender,&local,&epoch,&i64::try_from(e.sequence)?])?;
 if changed!=1{return Err("Leased shard replay".into());}
 tx.commit()?;super::super::reconcile::confirm_replay(db,required)?;
 let lease=retention::authorize_read(db,reader,&r.vault,&r.stripe,token,generation)?;
 verify_manifest(db)?;
 let bytes=retention::read_local(db,reader,&r.vault,&r.stripe,token,generation,r.slot,key_id,key,store)?;
 request.verify_response(&bytes)?;
 // Recheck the exact peer grant after actual read and replication, then
 // recheck lease and manifest. Return no bytes on loss of authority.
 let mut tx=db.transaction()?;
 tx.batch_execute("SET LOCAL statement_timeout='30s'; SET LOCAL lock_timeout='10s'")?;
 if admit(&mut tx,local,cert,e,body,r,Operation::Read)?!=required{return Err("Shard authority changed".into());}
 let last:i64=tx.query_one("SELECT sequence FROM mb_shard_wire_cursor WHERE sender=$1 AND recipient=$2 AND epoch=$3 FOR SHARE",&[&e.sender,&local,&epoch])?.get(0);
 if last!=i64::try_from(e.sequence)?{return Err("Concurrent shard request superseded read".into());}
 tx.commit()?;
 verify_manifest(db)?;
 if retention::authorize_read(db,reader,&r.vault,&r.stripe,token,generation)?!=lease||started.elapsed()>=Duration::from_secs(30){return Err("Leased shard read authority or deadline changed".into());}
 Ok(bytes)
}
type Admission=Arc<dyn Fn(&str,&PeerEnvelope,&[u8])->Res<Vec<u8>>+Send+Sync>;
#[derive(Clone)]
struct ShardState{admit:Admission,limit:Arc<Semaphore>,max:usize}
pub fn routes(admit:Admission)->Router{
 Router::new().route("/api/cluster/v1/vault-shard",post(handler))
    .with_state(ShardState{admit,limit:Arc::new(Semaphore::new(2)),max:MAX_WIRE})
}
pub fn leased_routes(admit:Admission)->Router{
 Router::new().route("/api/cluster/v1/vault-shard-read",post(handler))
    .with_state(ShardState{admit,limit:Arc::new(Semaphore::new(2)),max:4096})
}
async fn handler(State(state):State<ShardState>,req:Request)->Response{
 let forbidden=||StatusCode::FORBIDDEN.into_response();
 let Some(VerifiedPeer(Some(pin)))=req.extensions().get::<VerifiedPeer>().cloned() else{return forbidden();};
 if req.uri().query().is_some()||req.headers().get("content-type").and_then(|x|x.to_str().ok())!=Some("application/octet-stream"){
    return forbidden();
 }
 let mut headers=req.headers().get_all("x-mb-peer-envelope").iter();
 let Some(raw)=headers.next().and_then(|x|x.to_str().ok()) else{return forbidden();};
 if headers.next().is_some()||raw.len()>4096||raw.len()%2!=0{return forbidden();}
 let Ok(raw)=hex::decode(raw) else{return forbidden();};
 let Ok(e)=serde_json::from_slice::<PeerEnvelope>(&raw) else{return forbidden();};
 if e.channel!=Channel::VaultShard{return forbidden();}
 let Ok(permit)=state.limit.clone().try_acquire_owned() else{return StatusCode::SERVICE_UNAVAILABLE.into_response();};
 let Ok(Ok(body))=tokio::time::timeout(Duration::from_secs(30),to_bytes(req.into_body(),state.max)).await else{return StatusCode::PAYLOAD_TOO_LARGE.into_response();};
 match tokio::task::spawn_blocking(move||{let _permit=permit;(state.admit)(&pin,&e,&body)}).await{
    Ok(Ok(body))=>Response::builder().status(StatusCode::OK).header("content-type","application/octet-stream")
        .header("cache-control","no-store").body(Body::from(body)).unwrap(),
    _=>forbidden(),
 }
}
