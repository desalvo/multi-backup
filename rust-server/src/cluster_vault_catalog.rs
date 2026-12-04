//! Transactional immutable repair activation candidate. This is not a
//! distributed fencing service: the caller MUST be the independently
//! fenced, authenticated controller and provision exact catalog grants.
//! No public HTTP route, delete, GC, or automatic schema migration.
use multi_backup_core::cluster_vault::{SignedManifest,Target,storage::{Receipt,expected_receipt}};
use postgres::Client;
use serde_json::Value;
use sha2::{Digest,Sha256};
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
pub const SCHEMA:&str=r#"
CREATE TABLE IF NOT EXISTS mb_vault_repair_authority(
 singleton boolean PRIMARY KEY CHECK(singleton),cluster_id text NOT NULL,
 cluster_epoch bigint NOT NULL CHECK(cluster_epoch>0),controller text NOT NULL,
 sync_required integer NOT NULL CHECK(sync_required BETWEEN 1 AND 16),enabled boolean NOT NULL
);
CREATE TABLE IF NOT EXISTS mb_vault_generations(
 vault text NOT NULL,stripe text NOT NULL,generation bigint NOT NULL CHECK(generation>0),
 manifest jsonb NOT NULL,key_id text NOT NULL,
 PRIMARY KEY(vault,stripe,generation)
);
CREATE TABLE IF NOT EXISTS mb_vault_heads(
 vault text NOT NULL,stripe text NOT NULL,generation bigint NOT NULL,
 PRIMARY KEY(vault,stripe),FOREIGN KEY(vault,stripe,generation) REFERENCES mb_vault_generations(vault,stripe,generation)
);
CREATE TABLE IF NOT EXISTS mb_vault_repair_grants(
 vault text NOT NULL,stripe text NOT NULL,cluster_epoch bigint NOT NULL,controller text NOT NULL,
 enabled boolean NOT NULL,PRIMARY KEY(vault,stripe,cluster_epoch,controller)
);
CREATE TABLE IF NOT EXISTS mb_vault_activation_audit(
 vault text NOT NULL,stripe text NOT NULL,generation bigint NOT NULL,
 prior_generation bigint NOT NULL CHECK(prior_generation>0),cluster_epoch bigint NOT NULL,
 controller text NOT NULL,manifest_sha256 text NOT NULL CHECK(length(manifest_sha256)=64),
 committed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 PRIMARY KEY(vault,stripe,generation),
 FOREIGN KEY(vault,stripe,generation) REFERENCES mb_vault_generations(vault,stripe,generation),
 CHECK(generation>prior_generation)
);
"#;
#[derive(Clone,Copy)]
pub struct Authority<'a>{pub cluster:&'a str,pub epoch:i64,pub controller:&'a str}
fn digest(data:&[u8])->String{hex::encode(Sha256::digest(data))}
/// Re-verify every target from a trusted transport; do not accept receipts
/// or precomputed hashes supplied by a remote request as readback evidence.
/// A failed or ambiguous transaction NEVER deletes a staged generation.
pub fn activate<F>(db:&mut Client,authority:Authority<'_>,old:&SignedManifest,new:&SignedManifest,
    key_id:&str,key:&[u8;32],mut read:F)->Res<u64>
where F:FnMut(&Target,&Receipt)->Res<Vec<u8>>{
 let a=&old.manifest;let b=&new.manifest;
 if authority.epoch<=0||authority.cluster.is_empty()||authority.controller.is_empty()||
    key_id.is_empty()||key_id.len()>128||a.vault!=b.vault||a.stripe!=b.stripe||
    a.epoch==0||b.epoch<=a.epoch||a.profile!=b.profile||a.shard_size!=b.shard_size||
    a.shards.len()!=b.shards.len()||a.shards.iter().zip(&b.shards).any(|(x,y)|x.length!=y.length||x.sha256!=y.sha256)||
    b.shard_size.checked_mul(b.shards.len()).is_none_or(|n|n>64*1024*1024){
    return Err("Not a bounded content-preserving repair".into());
 }
 let prior=i64::try_from(a.epoch)?;let next=i64::try_from(b.epoch)?;
 // Authenticate both manifests and bind exact generations before I/O.
 for slot in 0..b.shards.len(){
    expected_receipt(old,&a.vault,&a.stripe,a.epoch,slot,key)?;
    expected_receipt(new,&a.vault,&a.stripe,b.epoch,slot,key)?;
 }
 let mut tx=db.transaction()?;
 tx.batch_execute("SET LOCAL synchronous_commit='remote_apply'; SET LOCAL statement_timeout='30s'; SET LOCAL lock_timeout='10s'")?;
 let ctl=tx.query_one("SELECT cluster_id,cluster_epoch,controller,sync_required,enabled FROM mb_vault_repair_authority WHERE singleton FOR SHARE",&[])?;
 if ctl.get::<_,String>(0)!=authority.cluster||ctl.get::<_,i64>(1)!=authority.epoch||
    ctl.get::<_,String>(2)!=authority.controller||!ctl.get::<_,bool>(4){return Err("Current fenced controller required".into());}
 let required:i32=ctl.get(3);
 let pg=tx.query_one("SELECT pg_is_in_recovery(),current_setting('synchronous_standby_names'),
    (SELECT count(DISTINCT NULLIF(application_name,'')) FROM pg_stat_replication WHERE state='streaming' AND sync_state IN ('sync','quorum'))",&[])?;
 if pg.get::<_,bool>(0)||pg.get::<_,String>(1).trim().is_empty()||pg.get::<_,i64>(2)<i64::from(required){
    return Err("Synchronous catalog protection unavailable".into());
 }
 let grant=tx.query_opt("SELECT enabled FROM mb_vault_repair_grants WHERE vault=$1 AND stripe=$2 AND cluster_epoch=$3 AND controller=$4 FOR SHARE",
    &[&a.vault,&a.stripe,&authority.epoch,&authority.controller])?.ok_or("Exact repair grant required")?;
 if !grant.get::<_,bool>(0){return Err("Repair grant revoked".into());}
 let head:i64=tx.query_one("SELECT generation FROM mb_vault_heads WHERE vault=$1 AND stripe=$2 FOR UPDATE",&[&a.vault,&a.stripe])?.get(0);
 if head!=prior&&head!=next{return Err("Stale generation or competing repair".into());}
 let row=tx.query_one("SELECT manifest,key_id FROM mb_vault_generations WHERE vault=$1 AND stripe=$2 AND generation=$3 FOR SHARE",&[&a.vault,&a.stripe,&prior])?;
 if row.get::<_,Value>(0)!=serde_json::to_value(old)?||row.get::<_,String>(1)!=key_id{return Err("Authoritative prior manifest mismatch".into());}
 let new_json=serde_json::to_value(new)?;
 // Check actual readback on every slot under the current exact authority.
 for (slot,s) in b.shards.iter().enumerate(){
    let r=expected_receipt(new,&a.vault,&a.stripe,b.epoch,slot,key)?;
    let data=read(&s.target,&r)?;
    if data.len()!=r.bytes||digest(&data)!=r.sha256{return Err("Independent full target readback required".into());}
 }
 let manifest_hash=digest(&serde_json::to_vec(new)?);
 if head==next{
    let existing=tx.query_one("SELECT manifest,key_id FROM mb_vault_generations WHERE vault=$1 AND stripe=$2 AND generation=$3",&[&a.vault,&a.stripe,&next])?;
    let audit=tx.query_one("SELECT prior_generation,manifest_sha256 FROM mb_vault_activation_audit WHERE vault=$1 AND stripe=$2 AND generation=$3",&[&a.vault,&a.stripe,&next])?;
    if existing.get::<_,Value>(0)!=new_json||existing.get::<_,String>(1)!=key_id||audit.get::<_,i64>(0)!=prior||audit.get::<_,String>(1)!=manifest_hash{
        return Err("Conflicting committed generation".into());
    }
 }else{
    tx.execute("INSERT INTO mb_vault_generations(vault,stripe,generation,manifest,key_id) VALUES($1,$2,$3,$4,$5)",&[&a.vault,&a.stripe,&next,&new_json,&key_id])?;
    if tx.execute("UPDATE mb_vault_heads SET generation=$1 WHERE vault=$2 AND stripe=$3 AND generation=$4",&[&next,&a.vault,&a.stripe,&prior])?!=1{
        return Err("Repair CAS failed".into());
    }
    tx.execute("INSERT INTO mb_vault_activation_audit(vault,stripe,generation,prior_generation,cluster_epoch,controller,manifest_sha256) VALUES($1,$2,$3,$4,$5,$6,$7)",
        &[&a.vault,&a.stripe,&next,&prior,&authority.epoch,&authority.controller,&manifest_hash])?;
 }
 tx.commit()?;super::reconcile::confirm_replay(db,required)?;Ok(b.epoch)
}

#[path="cluster_vault_retention.rs"]
pub mod retention;
#[path="cluster_vault_reshard.rs"]
pub mod reshard;

#[cfg(test)]mod tests{
 use super::*;
 use multi_backup_core::cluster_vault::{self as vault,Node,ClusterOffer,FailureDomain,Profile,Enrollment,storage::Store};
 use std::collections::BTreeMap;
 #[test]
 #[ignore="requires isolated PostgreSQL primary and two physical standbys"]
 fn physical_pg_repair_activation(){
    let socket=std::env::var("MB_OFFLINE_TEST_SOCKET").expect("isolated PG socket");
    assert!(socket.starts_with("/tmp/")&&socket.ends_with("/primary-sock"));
    let mut db=Client::connect(&format!("host={socket} port=25432 dbname=postgres sslmode=disable"),postgres::NoTls).unwrap();
    db.batch_execute("CREATE SCHEMA mb_vault_fixture; SET search_path TO mb_vault_fixture; SET synchronous_commit=remote_apply").unwrap();
    db.batch_execute(SCHEMA).unwrap();db.batch_execute(retention::SCHEMA).unwrap();
    let nodes:Vec<_>=(0..4).map(|i|Node{node_id:format!("n{i}"),hostname:format!("n{i}.site.example"),site:"site.example".into(),
      local_vault_ids:vec![],clustered:Some(ClusterOffer{failure_domain:FailureDomain::Server,storage_ids:vec![format!("d{i}")]})}).collect();
    let enrollment=Enrollment::new(&nodes).unwrap();let all=(0..4).map(|i|format!("d{i}")).collect::<Vec<_>>();
    let key=[17;32];let data=[vec![1;2048],vec![2;4096]];
    let (old,old_shards)=vault::encode(Profile{k:2,m:1},"vault","stripe",1,&enrollment,&all,&data,&key).unwrap();
    let missing=&old.manifest.shards[0].target.storage_id;
    let healthy:Vec<_>=all.iter().filter(|x|*x!=missing).cloned().collect();
    let mut supplied=old_shards.iter().cloned().map(Some).collect::<Vec<_>>();supplied[0]=None;
    let plan=vault::repair_plan(&old,"vault","stripe",1,2,&supplied,&enrollment,&healthy,&key).unwrap();
    let new=plan.candidate;
    let dirs=all.iter().map(|_|tempfile::tempdir().unwrap()).collect::<Vec<_>>();
    let mut stores=BTreeMap::new();
    for target in enrollment.eligible(&all).unwrap(){
        let i=all.iter().position(|x|x==&target.storage_id).unwrap();
        stores.insert(target.storage_id.clone(),Store::open(&dirs[i].path().canonicalize().unwrap(),target).unwrap());
    }
    // Real durable disk bytes, not a mock receipt; retain old generation.
    for (i,s) in old.manifest.shards.iter().enumerate().skip(1){
        stores[&s.target.storage_id].publish(&old,"vault","stripe",1,i,&key,&old_shards[i]).unwrap();
    }
    for (i,s) in new.manifest.shards.iter().enumerate(){
        stores[&s.target.storage_id].publish(&new,"vault","stripe",2,i,&key,&old_shards[i]).unwrap();
    }
    db.execute("INSERT INTO mb_vault_repair_authority VALUES(true,'c1',1,'n1',2,true)",&[]).unwrap();
    db.execute("INSERT INTO mb_vault_generations VALUES('vault','stripe',1,$1,'key1')",&[&serde_json::to_value(&old).unwrap()]).unwrap();
    db.execute("INSERT INTO mb_vault_heads VALUES('vault','stripe',1)",&[]).unwrap();
    db.execute("INSERT INTO mb_vault_repair_grants VALUES('vault','stripe',1,'n1',true)",&[]).unwrap();
    let auth=Authority{cluster:"c1",epoch:1,controller:"n1"};
    let reader=retention::Reader{cluster:"c1",epoch:1,principal:"reader1"};
    db.execute("INSERT INTO mb_vault_reader_grants VALUES('vault','stripe',1,'reader1',true)",&[]).unwrap();
    assert!(retention::acquire(&mut db,retention::Reader{principal:"other",..reader},"vault","stripe",60).is_err());
    assert!(retention::acquire(&mut db,reader,"vault","stripe",301).is_err());
    let old_lease=retention::acquire(&mut db,reader,"vault","stripe",60).unwrap();
    assert_eq!(old_lease.generation,1);
    let slot=1;let store=&stores[&old.manifest.shards[slot].target.storage_id];
    assert_eq!(retention::read_local(&mut db,reader,"vault","stripe",old_lease.token,1,slot,"key1",&key,store).unwrap(),old_shards[slot]);
    assert!(retention::read_local(&mut db,reader,"vault","stripe",old_lease.token,1,slot,"wrong",&key,store).is_err());
    assert!(retention::read_local(&mut db,reader,"vault","stripe",old_lease.token,1,slot,"key1",&[9;32],store).is_err());
    assert!(retention::read_local(&mut db,reader,"vault","stripe",old_lease.token,1,999,"key1",&key,store).is_err());
    assert!(retention::read_local(&mut db,reader,"vault","stripe",old_lease.token,2,slot,"key1",&key,store).is_err());
    assert_eq!(retention::authorize_read(&mut db,reader,"vault","stripe",old_lease.token,1).unwrap(),old_lease);
    assert!(retention::authorize_read(&mut db,reader,"vault","stripe",old_lease.token,2).is_err());
    assert!(retention::authorize_read(&mut db,retention::Reader{epoch:2,..reader},"vault","stripe",old_lease.token,1).is_err());
    assert!(retention::authorize_read(&mut db,reader,"vault","other",old_lease.token,1).is_err());
    db.execute("INSERT INTO mb_vault_reader_grants VALUES('vault','stripe',1,'reader2',true)",&[]).unwrap();
    let other=retention::Reader{principal:"reader2",..reader};
    assert!(retention::authorize_read(&mut db,other,"vault","stripe",old_lease.token,1).is_err());
    assert!(retention::release(&mut db,other,"vault","stripe",old_lease.token,1).is_err());
    db.execute("UPDATE mb_vault_reader_grants SET enabled=false WHERE principal='reader1'",&[]).unwrap();
    assert!(retention::authorize_read(&mut db,reader,"vault","stripe",old_lease.token,1).is_err());
    assert!(retention::release(&mut db,reader,"vault","stripe",old_lease.token,1).is_err());
    db.execute("UPDATE mb_vault_reader_grants SET enabled=true WHERE principal='reader1'",&[]).unwrap();
    assert!(retention::observe_retirement(&mut db,auth,"vault","stripe",1).is_err());
    let read=|t:&Target,r:&Receipt|stores[&t.storage_id].read(&new,"vault","stripe",2,r.slot,&key);
    assert!(activate(&mut db,Authority{controller:"n2",..auth},&old,&new,"key1",&key,|_,_|panic!("unauthorized read")).is_err());
    assert!(activate(&mut db,auth,&old,&new,"key1",&[9;32],|_,_|panic!("bad key read")).is_err());
    assert!(activate(&mut db,auth,&old,&new,"key1",&key,|t,r|if r.slot==2{Err("missing readback".into())}else{read(t,r)}).is_err());
    assert_eq!(db.query_one("SELECT generation FROM mb_vault_heads",&[]).unwrap().get::<_,i64>(0),1);
    assert_eq!(db.query_one("SELECT count(*) FROM mb_vault_generations",&[]).unwrap().get::<_,i64>(0),1);
    db.execute("UPDATE mb_vault_repair_grants SET enabled=false",&[]).unwrap();
    assert!(activate(&mut db,auth,&old,&new,"key1",&key,|_,_|panic!("revoked read")).is_err());
    db.execute("UPDATE mb_vault_repair_grants SET enabled=true",&[]).unwrap();
    assert_eq!(activate(&mut db,auth,&old,&new,"key1",&key,read).unwrap(),2);
    assert_eq!(activate(&mut db,auth,&old,&new,"key1",&key,read).unwrap(),2);
    assert_eq!(db.query_one("SELECT count(*) FROM mb_vault_activation_audit",&[]).unwrap().get::<_,i64>(0),1);
    assert_eq!(db.query_one("SELECT count(*) FROM mb_vault_generations",&[]).unwrap().get::<_,i64>(0),2);
    assert_eq!(db.query_one("SELECT generation FROM mb_vault_heads",&[]).unwrap().get::<_,i64>(0),2);
    for (i,s) in old.manifest.shards.iter().enumerate().skip(1){assert_eq!(stores[&s.target.storage_id].read(&old,"vault","stripe",1,i,&key).unwrap(),old_shards[i]);}
    println!("PASS physical PostgreSQL EC repair activation CAS, exact full disk readback, revoked controller/grant denial, idempotent retry and old generation retained");
    // All read leases and retirement observations are durable on the
    // authoritative primary. No physical deletion is attempted.
    assert!(retention::observe_retirement(&mut db,auth,"vault","stripe",1).is_err());
    db.execute("INSERT INTO mb_vault_retention VALUES('vault','stripe',1,clock_timestamp()+interval '1 hour',false)",&[]).unwrap();
    assert!(retention::observe_retirement(&mut db,auth,"vault","stripe",1).is_err());
    db.execute("UPDATE mb_vault_retention SET not_before=clock_timestamp()-interval '1 hour',legal_hold=true",&[]).unwrap();
    assert!(retention::observe_retirement(&mut db,auth,"vault","stripe",1).is_err());
    db.execute("UPDATE mb_vault_retention SET legal_hold=false",&[]).unwrap();
    assert!(retention::observe_retirement(&mut db,auth,"vault","stripe",1).is_err());
    assert_eq!(retention::renew(&mut db,reader,"vault","stripe",old_lease.token,60).unwrap().generation,1);
    let new_lease=retention::acquire(&mut db,reader,"vault","stripe",60).unwrap();
    assert_eq!(new_lease.generation,2);
    assert_eq!(retention::read_local(&mut db,reader,"vault","stripe",old_lease.token,1,slot,"key1",&key,store).unwrap(),old_shards[slot]);
    let new_store=&stores[&new.manifest.shards[slot].target.storage_id];
    assert_eq!(retention::read_local(&mut db,reader,"vault","stripe",new_lease.token,2,slot,"key1",&key,new_store).unwrap(),old_shards[slot]);
    assert_eq!(retention::authorize_read(&mut db,reader,"vault","stripe",old_lease.token,1).unwrap().generation,1);
    assert!(retention::release(&mut db,reader,"vault","stripe",new_lease.token,1).is_err());
    assert!(retention::release(&mut db,other,"vault","stripe",new_lease.token,2).is_err());
    retention::release(&mut db,reader,"vault","stripe",new_lease.token,2).unwrap();
    assert!(retention::read_local(&mut db,reader,"vault","stripe",new_lease.token,2,slot,"key1",&key,new_store).is_err());
    retention::release(&mut db,reader,"vault","stripe",new_lease.token,2).unwrap();
    println!("PASS physical local immutable shard read gated by exact lease, catalog manifest, key and generation; released read denied");
    assert!(retention::authorize_read(&mut db,reader,"vault","stripe",new_lease.token,2).is_err());
    assert!(retention::renew(&mut db,reader,"vault","stripe",new_lease.token,60).is_err());
    // Simulate an apparent future deadline after clock rollback: explicit
    // release is irreversible independently of the wall-clock deadline.
    db.execute("UPDATE mb_vault_reader_leases SET expires_at=clock_timestamp()+interval '1 hour' WHERE token=$1",&[&new_lease.token.to_string()]).unwrap();
    assert!(retention::authorize_read(&mut db,reader,"vault","stripe",new_lease.token,2).is_err());
    assert!(retention::renew(&mut db,reader,"vault","stripe",new_lease.token,60).is_err());
    retention::release(&mut db,reader,"vault","stripe",new_lease.token,2).unwrap();
    assert_eq!(db.query_one("SELECT count(*) FROM mb_vault_reader_leases WHERE released",&[]).unwrap().get::<_,i64>(0),1);
    // Fixture-only time advancement by expiring the old token.
    db.execute("UPDATE mb_vault_reader_leases SET expires_at=clock_timestamp()-interval '1 second' WHERE generation=1",&[]).unwrap();
    assert!(retention::renew(&mut db,reader,"vault","stripe",old_lease.token,60).is_err());
    assert!(retention::authorize_read(&mut db,reader,"vault","stripe",old_lease.token,1).is_err());
    assert!(retention::observe_retirement(&mut db,Authority{controller:"n2",..auth},"vault","stripe",1).is_err());
    assert!(retention::observe_retirement(&mut db,auth,"vault","stripe",1).unwrap());
    assert!(!retention::observe_retirement(&mut db,auth,"vault","stripe",1).unwrap());
    retention::revalidate_retirement(&mut db,auth,"vault","stripe",1).unwrap();
    db.execute("UPDATE mb_vault_repair_grants SET enabled=false",&[]).unwrap();
    assert!(retention::revalidate_retirement(&mut db,auth,"vault","stripe",1).is_err());
    db.execute("UPDATE mb_vault_repair_grants SET enabled=true",&[]).unwrap();
    db.execute("UPDATE mb_vault_retention SET legal_hold=true",&[]).unwrap();
    assert!(retention::revalidate_retirement(&mut db,auth,"vault","stripe",1).is_err());
    assert!(retention::observe_retirement(&mut db,auth,"vault","stripe",1).is_err());
    assert_eq!(db.query_one("SELECT count(*) FROM mb_vault_retirement_candidates",&[]).unwrap().get::<_,i64>(0),1);
    for (i,s) in old.manifest.shards.iter().enumerate().skip(1){assert_eq!(stores[&s.target.storage_id].read(&old,"vault","stripe",1,i,&key).unwrap(),old_shards[i]);}
    assert_eq!(db.query_one("SELECT count(*) FROM mb_vault_reader_leases WHERE expires_at<=clock_timestamp()",&[]).unwrap().get::<_,i64>(0),2);
    println!("PASS physical EC reader exact admission, revoked grant/epoch/owner denial, durable idempotent release and no revival");
    println!("PASS physical EC reader leases bound to generation, active/expired lease, retention and legal hold denial, idempotent retirement observation without deletion");
    // Profile-changing batch: derive from the current 2+1 stripe, stage
    // real 2+2 bytes under a disjoint stripe, then transactionally publish
    // the mapping. Retain the old head; no automatic object routing or GC.
    db.batch_execute(reshard::SCHEMA).unwrap();
    let old_ids=vec!["stripe".to_owned()];let new_ids=vec!["resharded".to_owned()];
    let supplied=new.manifest.shards.iter().enumerate().map(|(i,s)|Some(stores[&s.target.storage_id].read(&new,"vault","stripe",2,i,&key).unwrap())).collect::<Vec<_>>();
    let batch=vault::reencode_batch("vault",2,3,&[vault::OldStripe{expected_id:"stripe",manifest:&new,shards:&supplied}],Profile{k:2,m:2},&new_ids,&enrollment,&all,&key).unwrap();
    let (m,bytes)=&batch.stripes[0];
    for (i,s) in m.manifest.shards.iter().enumerate(){stores[&s.target.storage_id].publish(m,"vault","resharded",3,i,&key,&bytes[i]).unwrap();}
    db.execute("INSERT INTO mb_vault_repair_grants VALUES('vault','resharded',1,'n1',true)",&[]).unwrap();
    let fetch=|manifest:&SignedManifest,t:&Target,r:&Receipt|stores[&t.storage_id].read(manifest,"vault",&manifest.manifest.stripe,manifest.manifest.epoch,r.slot,&key);
    assert!(reshard::publish(&mut db,Authority{controller:"n2",..auth},"vault","batch1",2,3,&old_ids,&new_ids,Profile{k:2,m:2},&enrollment,&all,"key1",&key,|_,_,_|panic!("unauthorized read")).is_err());
    assert!(reshard::publish(&mut db,auth,"vault","batch1",2,3,&old_ids,&new_ids,Profile{k:2,m:2},&enrollment,&all,"key1",&key,|m,t,r|if m.manifest.epoch==3&&r.slot==3{Err("missing staged shard".into())}else{fetch(m,t,r)}).is_err());
    assert_eq!(db.query_one("SELECT count(*) FROM mb_vault_reshard_batches",&[]).unwrap().get::<_,i64>(0),0);
    assert_eq!(reshard::publish(&mut db,auth,"vault","batch1",2,3,&old_ids,&new_ids,Profile{k:2,m:2},&enrollment,&all,"key1",&key,fetch).unwrap(),2);
    assert_eq!(reshard::publish(&mut db,auth,"vault","batch1",2,3,&old_ids,&new_ids,Profile{k:2,m:2},&enrollment,&all,"key1",&key,fetch).unwrap(),2);
    assert!(reshard::publish(&mut db,auth,"vault","batch2",2,3,&old_ids,&new_ids,Profile{k:2,m:2},&enrollment,&all,"key1",&key,fetch).is_err());
    assert_eq!(db.query_one("SELECT count(*) FROM mb_vault_heads",&[]).unwrap().get::<_,i64>(0),2);
    assert_eq!(db.query_one("SELECT count(*) FROM mb_vault_reshard_mapping",&[]).unwrap().get::<_,i64>(0),2);
    assert_eq!(db.query_one("SELECT generation FROM mb_vault_heads WHERE stripe='stripe'",&[]).unwrap().get::<_,i64>(0),2);
    println!("PASS physical profile-changing EC 2+1 to 2+2, verified staged bytes, transactional mapping, exact retry, old head retained");
    db.execute("INSERT INTO mb_vault_reader_grants VALUES('vault','resharded',1,'reader1',true)",&[]).unwrap();
    let src_lease=retention::acquire(&mut db,reader,"vault","stripe",60).unwrap();
    let dst_lease=retention::acquire(&mut db,reader,"vault","resharded",60).unwrap();
    let target_store=&stores[&m.manifest.shards[0].target.storage_id];
    let mapped=|db:&mut Client,source,dest|reshard::read_mapped_local(db,reader,"vault","stripe",2,0,source,dest,"key1",&key,target_store);
    assert_eq!(mapped(&mut db,src_lease.token,dst_lease.token).unwrap(),data[0]);
    assert!(mapped(&mut db,dst_lease.token,src_lease.token).is_err());
    db.execute("UPDATE mb_vault_reader_grants SET enabled=false WHERE stripe='resharded'",&[]).unwrap();
    assert!(mapped(&mut db,src_lease.token,dst_lease.token).is_err());
    db.execute("UPDATE mb_vault_reader_grants SET enabled=true WHERE stripe='resharded'",&[]).unwrap();
    // Tamper fixture-only relational mapping: batch and old digest protect it.
    db.execute("UPDATE mb_vault_reshard_mapping SET new_slot=2 WHERE old_slot=0",&[]).unwrap();
    assert!(mapped(&mut db,src_lease.token,dst_lease.token).is_err());
    db.execute("UPDATE mb_vault_reshard_mapping SET new_slot=0 WHERE old_slot=0",&[]).unwrap();
    assert_eq!(mapped(&mut db,src_lease.token,dst_lease.token).unwrap(),data[0]);
    retention::release(&mut db,reader,"vault","resharded",dst_lease.token,3).unwrap();
    assert!(mapped(&mut db,src_lease.token,dst_lease.token).is_err());
    retention::release(&mut db,reader,"vault","stripe",src_lease.token,2).unwrap();
    println!("PASS physical EC mapped ciphertext read via two exact leases, original digest, tamper and revocation denial");

    // Actual mTLS leased shard read, on the same HTTPS listener as health.
    // Wire identity is independently bound to an enrolled node and a
    // namespaced reader grant, never a caller-provided principal.
    {
      use multi_backup_core::cluster_transport::{Channel,PeerEnvelope,sign_peer,peer_public_key,Endpoint,Network,HeartbeatClient,SequenceStore,shard_wire::LeasedRead};
      use rustls::pki_types::{CertificateDer,PrivateKeyDer};
      use sha2::{Digest,Sha256};
      use std::sync::Arc;
      let cert_dir=std::path::Path::new(&socket).parent().unwrap();
      let cert=|name:&str|CertificateDer::from(std::fs::read(cert_dir.join(format!("{name}.der"))).unwrap());
      let private=|name:&str|PrivateKeyDer::try_from(std::fs::read(cert_dir.join(format!("{name}-key.der"))).unwrap()).unwrap();
      let pin=hex::encode(Sha256::digest(cert("peer").as_ref()));
      let target=&new.manifest.shards[0].target;
      let local=target.node_id.clone();
      let receipt=vault::storage::expected_receipt(&new,"vault","stripe",2,0,&key).unwrap();
      let shard_index=all.iter().position(|x|x==&target.storage_id).unwrap();
      let receiver=Arc::new(Store::open(&dirs[shard_index].path().canonicalize().unwrap(),target.clone()).unwrap());
      db.batch_execute(super::super::peer::SCHEMA).unwrap();
      db.batch_execute(super::super::https::shard::SCHEMA).unwrap();
      db.execute("INSERT INTO mb_peer_control VALUES(true,'c1',1,2)",&[]).unwrap();
      let peer_key=peer_public_key(&[9;32]).unwrap().to_vec();
      let server_key=peer_public_key(&[8;32]).unwrap().to_vec();
      db.execute("INSERT INTO mb_peer_enrolled VALUES('peer-reader','boot',1,$1,$2,true),($3,'server-boot',1,$4,$5,true)",&[&peer_key,&pin,&local,&server_key,&"a".repeat(64)]).unwrap();
      db.execute("INSERT INTO mb_shard_grants VALUES('peer-reader',$1,1,'vault','stripe',2,0,$2,$3,$4,true,false)",&[&local,&receipt.storage_id,&i64::try_from(receipt.bytes).unwrap(),&receipt.sha256]).unwrap();
      db.execute("INSERT INTO mb_vault_reader_grants VALUES('vault','stripe',1,'peer:peer-reader',true)",&[]).unwrap();
      let peer_reader=retention::Reader{cluster:"c1",epoch:1,principal:"peer:peer-reader"};
      let lease=retention::acquire(&mut db,peer_reader,"vault","stripe",120).unwrap();
      let req=LeasedRead{lease:lease.token.to_string(),expected:receipt.clone()};
      let mut wrong=req.clone();wrong.lease=src_lease.token.to_string();
      let sock=socket.clone();let node=local.clone();
      let route=super::super::https::shard::leased_routes(Arc::new(move|actual,e,body|{
        let mut connection=Client::connect(&format!("host={sock} port=25432 dbname=postgres sslmode=disable connect_timeout=5"),postgres::NoTls)?;
        connection.batch_execute("SET search_path TO mb_vault_fixture; SET statement_timeout='30s'")?;
        super::super::https::shard::receive_leased(&mut connection,&node,actual,e,body,"key1",&key,&receiver)
      }));
      let app=axum::Router::new().route("/healthz",axum::routing::get(||async{"ok"})).merge(route);
      let acceptor=super::super::https::PeerAcceptor::new(vec![cert("ca")],vec![cert("server")],private("server")).unwrap();
      let listener=std::net::TcpListener::bind("127.0.0.1:0").unwrap();listener.set_nonblocking(true).unwrap();let addr=listener.local_addr().unwrap();
      let rt=tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
      let server=rt.block_on(async{let server=axum_server::from_tcp(listener).unwrap().acceptor(acceptor);tokio::spawn(async move{server.serve(app.into_make_service()).await.unwrap();})});
      let endpoint=Endpoint{origin:format!("https://localhost:{}",addr.port()),network:Network::Wan,allow_wan:true};
      let client=|name:&str|HeartbeatClient::new(&endpoint,&local,vec![cert("ca")],vec![cert(name)],private(name)).unwrap();
      let t=tempfile::tempdir_in(cert_dir).unwrap();let root=t.path().canonicalize().unwrap();
      let mut counter=SequenceStore::init(&root,"c1","peer-reader",1,[8;32]).unwrap();
      let clock:i64=db.query_one("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint",&[]).unwrap().get(0);
      assert!(client("other").leased_shard(&mut counter,"boot",clock as u64,&[9;32],&req).is_err());
      assert!(client("peer").leased_shard(&mut counter,"boot",clock as u64,&[9;32],&wrong).is_err());
      assert_eq!(client("peer").leased_shard(&mut counter,"boot",clock as u64,&[9;32],&req).unwrap(),old_shards[0]);
      // A stale counter cannot replay a valid signed request.
      let body=req.encode().unwrap();
      let mut e=PeerEnvelope{cluster:"c1".into(),sender:"peer-reader".into(),recipient:local.clone(),boot_id:"boot".into(),epoch:1,channel:Channel::VaultShard,sequence:3,issued_at:clock as u64,body_sha256:hex::encode(Sha256::digest(&body)),signature:String::new()};
      sign_peer(&mut e,&[9;32]).unwrap();
      let store=&stores[&receipt.storage_id];
      assert!(super::super::https::shard::receive_leased(&mut db,&local,&pin,&e,&body,"key1",&key,store).is_err());
      db.execute("UPDATE mb_shard_grants SET can_read=false",&[]).unwrap();
      assert!(client("peer").leased_shard(&mut counter,"boot",clock as u64,&[9;32],&req).is_err());
      db.execute("UPDATE mb_shard_grants SET can_read=true",&[]).unwrap();
      db.execute("UPDATE mb_vault_reader_grants SET enabled=false WHERE principal='peer:peer-reader'",&[]).unwrap();
      assert!(client("peer").leased_shard(&mut counter,"boot",clock as u64,&[9;32],&req).is_err());
      db.execute("UPDATE mb_vault_reader_grants SET enabled=true WHERE principal='peer:peer-reader'",&[]).unwrap();
      assert_eq!(client("peer").leased_shard(&mut counter,"boot",clock as u64,&[9;32],&req).unwrap(),old_shards[0]);
      retention::release(&mut db,peer_reader,"vault","stripe",lease.token,2).unwrap();
      assert!(client("peer").leased_shard(&mut counter,"boot",clock as u64,&[9;32],&req).is_err());
      assert_eq!(db.query_one("SELECT sequence FROM mb_shard_wire_cursor",&[]).unwrap().get::<_,i64>(0),7);
      server.abort();rt.block_on(async{let _=server.await;});
      println!("PASS physical mTLS leased shard read, exact catalog/peer/lease, replay and revocation denial, no unleased fallback");
    }

 }
}
