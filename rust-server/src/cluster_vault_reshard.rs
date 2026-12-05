//! Bounded transactional profile-changing EC publication. The existing
//! catalog heads remain valid; higher-level object routing must explicitly
//! consume the committed mapping before any old-generation retirement.
//! No delete, no automatic cutover, no production distributed fence claim.
use super::{Authority,Res,digest};
use multi_backup_core::cluster_vault::{self as vault,Enrollment,OldStripe,Profile,SignedManifest,Target,storage::{Receipt,expected_receipt}};
use postgres::Client;
use serde_json::Value;
use std::collections::{BTreeMap,BTreeSet};
pub const SCHEMA:&str=r#"
CREATE TABLE IF NOT EXISTS mb_vault_reshard_batches(
 vault text NOT NULL,batch_id text NOT NULL,old_generation bigint NOT NULL CHECK(old_generation>0),
 new_generation bigint NOT NULL CHECK(new_generation>old_generation),
 cluster_epoch bigint NOT NULL CHECK(cluster_epoch>0),controller text NOT NULL,key_id text NOT NULL,
 source_manifests jsonb NOT NULL,target_manifests jsonb NOT NULL,mapping jsonb NOT NULL,
 committed_at timestamptz NOT NULL DEFAULT clock_timestamp(),PRIMARY KEY(vault,batch_id)
);
CREATE TABLE IF NOT EXISTS mb_vault_reshard_mapping(
 vault text NOT NULL,batch_id text NOT NULL,old_stripe text NOT NULL,old_generation bigint NOT NULL,old_slot integer NOT NULL CHECK(old_slot BETWEEN 0 AND 11),
 new_stripe text NOT NULL,new_generation bigint NOT NULL,new_slot integer NOT NULL CHECK(new_slot BETWEEN 0 AND 11),
 PRIMARY KEY(vault,old_stripe,old_generation,old_slot),
 UNIQUE(vault,new_stripe,new_generation,new_slot),
 FOREIGN KEY(vault,batch_id) REFERENCES mb_vault_reshard_batches(vault,batch_id),
 FOREIGN KEY(vault,old_stripe,old_generation) REFERENCES mb_vault_generations(vault,stripe,generation),
 FOREIGN KEY(vault,new_stripe,new_generation) REFERENCES mb_vault_generations(vault,stripe,generation)
);
"#;
fn id(s:&str)->bool{!s.is_empty()&&s.len()<=128&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
/// A trusted, independently fenced controller provides fixed enrollment,
/// old/current and new/disjoint stripe IDs, and a real bounded read adapter.
/// Derive the new authenticated manifests and mapping from old ciphertext;
/// every staged new shard must match the derived bytes before publication.
/// Lock old heads in sorted order and preserve both generations. Exact
/// retry succeeds only with identical manifests, mapping and authority.
pub fn publish<F>(db:&mut Client,a:Authority<'_>,vault_id:&str,batch_id:&str,old_epoch:u64,new_epoch:u64,
 old_ids:&[String],new_ids:&[String],profile:Profile,enrollment:&Enrollment,healthy:&[String],
 key_id:&str,key:&[u8;32],mut read:F)->Res<usize>
 where F:FnMut(&SignedManifest,&Target,&Receipt)->Res<Vec<u8>>{
 if a.epoch<=0||!id(vault_id)||!id(batch_id)||!id(key_id)||old_epoch==0||new_epoch<=old_epoch||
 old_ids.is_empty()||old_ids.len()>8||new_ids.is_empty()||new_ids.len()>48||
 old_ids.iter().chain(new_ids).any(|s|!id(s))||
 old_ids.iter().chain(new_ids).collect::<BTreeSet<_>>().len()!=old_ids.len()+new_ids.len(){return Err("Invalid bounded reshard batch identity".into());}
 let prior=i64::try_from(old_epoch)?;let next=i64::try_from(new_epoch)?;
 let mut tx=db.transaction()?;
 tx.batch_execute("SET LOCAL synchronous_commit='remote_apply'; SET LOCAL statement_timeout='30s'; SET LOCAL lock_timeout='10s'")?;
 let ctl=tx.query_one("SELECT cluster_id,cluster_epoch,controller,sync_required,enabled FROM mb_vault_repair_authority WHERE singleton FOR SHARE",&[])?;
 if ctl.get::<_,String>(0)!=a.cluster||ctl.get::<_,i64>(1)!=a.epoch||ctl.get::<_,String>(2)!=a.controller||!ctl.get::<_,bool>(4){return Err("Current fenced controller required".into());}
 let required:i32=ctl.get(3);
 let pg=tx.query_one("SELECT pg_is_in_recovery(),current_setting('synchronous_standby_names'),(SELECT count(DISTINCT NULLIF(r.application_name,'')) FROM pg_stat_replication r JOIN pg_stat_ssl s USING(pid) WHERE r.state='streaming' AND s.ssl AND r.sync_state IN ('sync','quorum'))",&[])?;
 if pg.get::<_,bool>(0)||pg.get::<_,String>(1).trim().is_empty()||pg.get::<_,i64>(2)<i64::from(required){return Err("Synchronous TLS catalog protection unavailable".into());}
 // Serialize all operations for this vault across disjoint source sets;
 // unique catalog constraints remain the final guard.
 tx.query_one("SELECT pg_advisory_xact_lock(hashtextextended($1, 9383))",&[&vault_id])?;
 let mut ids=old_ids.iter().chain(new_ids).collect::<Vec<_>>();ids.sort();
 for stripe in ids{
 let grant=tx.query_opt("SELECT enabled FROM mb_vault_repair_grants WHERE vault=$1 AND stripe=$2 AND cluster_epoch=$3 AND controller=$4 FOR SHARE",&[&vault_id,&stripe,&a.epoch,&a.controller])?.ok_or("Exact source and target reshard grant required")?;
 if !grant.get::<_,bool>(0){return Err("Reshard grant revoked".into());}
 }
 let mut sorted=old_ids.to_vec();sorted.sort();let mut manifests=BTreeMap::new();let mut budget=0usize;
 for stripe in &sorted{
 let h=tx.query_one("SELECT generation FROM mb_vault_heads WHERE vault=$1 AND stripe=$2 FOR UPDATE",&[&vault_id,&stripe])?;
 if h.get::<_,i64>(0)!=prior{return Err("Stale reshard source head".into());}
 let row=tx.query_one("SELECT manifest,key_id FROM mb_vault_generations WHERE vault=$1 AND stripe=$2 AND generation=$3 FOR SHARE",&[&vault_id,&stripe,&prior])?;
 if row.get::<_,String>(1)!=key_id{return Err("Reshard key identity mismatch".into());}
 let m:SignedManifest=serde_json::from_value(row.get(0))?;
 for slot in 0..m.manifest.shards.len(){expected_receipt(&m,vault_id,stripe,old_epoch,slot,key)?;}
 budget=budget.checked_add(m.manifest.shard_size.checked_mul(m.manifest.shards.len()).ok_or("Reshard overflow")?).ok_or("Reshard overflow")?;
 if budget>64*1024*1024{return Err("Reshard source budget exceeded".into());}
 manifests.insert(stripe.clone(),m);
 }
 let mut source=Vec::new();let mut supplied=Vec::new();
 for stripe in old_ids{
 let m=&manifests[stripe];let mut bytes=Vec::new();
 for (slot,s) in m.manifest.shards.iter().enumerate(){
 let r=expected_receipt(m,vault_id,stripe,old_epoch,slot,key)?;
 // Missing/corrupt source may be recovered by authenticated parity.
 let b=read(m,&s.target,&r).ok().filter(|v|v.len()==r.bytes&&digest(v)==r.sha256);
 bytes.push(b);
 }
 source.push(m);supplied.push(bytes);
 }
 let old=old_ids.iter().zip(source.iter()).zip(supplied.iter()).map(|((id,m),bytes)|OldStripe{expected_id:id,manifest:m,shards:bytes}).collect::<Vec<_>>();
 let batch=vault::reencode_batch(vault_id,old_epoch,new_epoch,&old,profile,new_ids,enrollment,healthy,key)?;
 for (m,bytes) in &batch.stripes{
 for (slot,s) in m.manifest.shards.iter().enumerate(){
 let r=expected_receipt(m,vault_id,&m.manifest.stripe,new_epoch,slot,key)?;
 let actual=read(m,&s.target,&r)?;
 if actual.len()!=r.bytes||digest(&actual)!=r.sha256||actual!=bytes[slot]{return Err("Reshard staged readback mismatch".into());}
 }
 }
 let source_json=serde_json::to_value(&source)?;
 let target_json=serde_json::to_value(batch.stripes.iter().map(|(m,_)|m).collect::<Vec<_>>())?;
 let mapping_json=serde_json::to_value(&batch.mapping)?;
 let existing=tx.query_opt("SELECT old_generation,new_generation,cluster_epoch,controller,key_id,source_manifests,target_manifests,mapping FROM mb_vault_reshard_batches WHERE vault=$1 AND batch_id=$2 FOR UPDATE",&[&vault_id,&batch_id])?;
 if let Some(row)=existing{
 if row.get::<_,i64>(0)!=prior||row.get::<_,i64>(1)!=next||row.get::<_,i64>(2)!=a.epoch||row.get::<_,String>(3)!=a.controller||row.get::<_,String>(4)!=key_id||
 row.get::<_,Value>(5)!=source_json||row.get::<_,Value>(6)!=target_json||row.get::<_,Value>(7)!=mapping_json{return Err("Conflicting reshard batch retry".into());}
 let count:i64=tx.query_one("SELECT count(*) FROM mb_vault_reshard_mapping WHERE vault=$1 AND batch_id=$2",&[&vault_id,&batch_id])?.get(0);
 if usize::try_from(count)?!=batch.mapping.len(){return Err("Incomplete committed reshard mapping".into());}
 for (old,os,new,ns) in &batch.mapping{
 let row=tx.query_one("SELECT new_stripe,new_generation,new_slot,batch_id FROM mb_vault_reshard_mapping WHERE vault=$1 AND old_stripe=$2 AND old_generation=$3 AND old_slot=$4 FOR SHARE",&[&vault_id,&old,&prior,&i32::try_from(*os)?])?;
 if row.get::<_,String>(0)!=*new||row.get::<_,i64>(1)!=next||row.get::<_,i32>(2)!=i32::try_from(*ns)?||row.get::<_,String>(3)!=batch_id{return Err("Committed mapping differs from authenticated source".into());}
 }
 for (m,_) in &batch.stripes{
 let row=tx.query_one("SELECT g.manifest,g.key_id,h.generation FROM mb_vault_heads h JOIN mb_vault_generations g USING(vault,stripe,generation) WHERE h.vault=$1 AND h.stripe=$2 FOR SHARE OF h,g",&[&vault_id,&m.manifest.stripe])?;
 if row.get::<_,Value>(0)!=serde_json::to_value(m)?||row.get::<_,String>(1)!=key_id||row.get::<_,i64>(2)!=next{return Err("Committed target catalog mismatch".into());}
 }
 }else{
 for (m,_) in &batch.stripes{
 if tx.query_opt("SELECT generation FROM mb_vault_heads WHERE vault=$1 AND stripe=$2 FOR UPDATE",&[&vault_id,&m.manifest.stripe])?.is_some(){return Err("Target stripe already exists".into());}
 tx.execute("INSERT INTO mb_vault_generations(vault,stripe,generation,manifest,key_id) VALUES($1,$2,$3,$4,$5)",&[&vault_id,&m.manifest.stripe,&next,&serde_json::to_value(m)?,&key_id])?;
 tx.execute("INSERT INTO mb_vault_heads(vault,stripe,generation) VALUES($1,$2,$3)",&[&vault_id,&m.manifest.stripe,&next])?;
 }
 tx.execute("INSERT INTO mb_vault_reshard_batches(vault,batch_id,old_generation,new_generation,cluster_epoch,controller,key_id,source_manifests,target_manifests,mapping) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",&[&vault_id,&batch_id,&prior,&next,&a.epoch,&a.controller,&key_id,&source_json,&target_json,&mapping_json])?;
 for (old,os,new,ns) in &batch.mapping{
 tx.execute("INSERT INTO mb_vault_reshard_mapping(vault,batch_id,old_stripe,old_generation,old_slot,new_stripe,new_generation,new_slot) VALUES($1,$2,$3,$4,$5,$6,$7,$8)",&[&vault_id,&batch_id,&old,&prior,&i32::try_from(*os)?,&new,&next,&i32::try_from(*ns)?])?;
 }
 }
 let count=batch.mapping.len();tx.commit()?;super::super::reconcile::confirm_replay(db,required)?;
 let row=db.query_one("SELECT b.mapping,b.cluster_epoch,b.controller,a.cluster_id,a.cluster_epoch,a.controller,a.enabled FROM mb_vault_reshard_batches b CROSS JOIN mb_vault_repair_authority a WHERE b.vault=$1 AND b.batch_id=$2 AND a.singleton",&[&vault_id,&batch_id])?;
 if row.get::<_,Value>(0)!=mapping_json||row.get::<_,i64>(1)!=a.epoch||row.get::<_,String>(2)!=a.controller||row.get::<_,String>(3)!=a.cluster||row.get::<_,i64>(4)!=a.epoch||row.get::<_,String>(5)!=a.controller||!row.get::<_,bool>(6){return Err("Committed reshard authority changed before acknowledgement; reread catalog".into());}Ok(count)
}

/// Resolve and read an explicitly mapped ciphertext chunk through a new
/// immutable stripe. Both original and target require independent grants
/// and live exact leases owned by the same reader. No implicit grant,
/// automatic cutover, or retired-source bypass. The old signed padded
/// digest is checked after truncating the new data slot and restoring the
/// original padding. Return ciphertext only.
pub fn read_mapped_local(db:&mut Client,reader:super::retention::Reader<'_>,vault:&str,
 old_stripe:&str,old_generation:i64,old_slot:usize,old_token:uuid::Uuid,
 target_token:uuid::Uuid,key_id:&str,key:&[u8;32],store:&vault::storage::Store)->Res<Vec<u8>>{
 use super::retention::{authorize_read,read_local};
 if old_generation<=0||old_slot>11||!id(vault)||!id(old_stripe)||!id(key_id){return Err("Invalid mapped ciphertext read scope".into());}
 let source_lease=authorize_read(db,reader,vault,old_stripe,old_token,old_generation)?;
 let os=i32::try_from(old_slot)?;
 // Require matching source and target manifests in the committed batch
 // as well as an exact relational mapping. Both are independently MACed.
 let mapping_sql="SELECT m.new_stripe,m.new_generation,m.new_slot,m.batch_id,b.mapping,b.source_manifests,b.target_manifests,b.key_id,og.manifest,ng.manifest,og.key_id,ng.key_id
 FROM mb_vault_reshard_mapping m JOIN mb_vault_reshard_batches b USING(vault,batch_id)
 JOIN mb_vault_generations og ON og.vault=m.vault AND og.stripe=m.old_stripe AND og.generation=m.old_generation
 JOIN mb_vault_generations ng ON ng.vault=m.vault AND ng.stripe=m.new_stripe AND ng.generation=m.new_generation
 WHERE m.vault=$1 AND m.old_stripe=$2 AND m.old_generation=$3 AND m.old_slot=$4
 AND b.old_generation=m.old_generation AND b.new_generation=m.new_generation";
 let row=db.query_one(mapping_sql,&[&vault,&old_stripe,&old_generation,&os])?;
 let target:String=row.get(0);let generation:i64=row.get(1);let slot=usize::try_from(row.get::<_,i32>(2))?;let batch:String=row.get(3);
 let mapping:Value=row.get(4);let sources:Value=row.get(5);let targets:Value=row.get(6);
 let old_json:Value=row.get(8);let new_json:Value=row.get(9);
 if generation<=old_generation||!id(&target)||target==old_stripe||
 [7,10,11].iter().any(|i|row.get::<_,String>(*i)!=key_id){return Err("Mapped key or generation mismatch".into());}
 let tuples:Vec<(String,usize,String,usize)>=serde_json::from_value(mapping.clone())?;
 if tuples.len()>96||tuples.iter().filter(|(o,s,n,t)|o==old_stripe&&*s==old_slot&&n==&target&&*t==slot).count()!=1||
 tuples.iter().filter(|(o,s,_,_)|o==old_stripe&&*s==old_slot).count()!=1{return Err("Ambiguous mapping".into());}
 if !sources.as_array().is_some_and(|a|a.iter().filter(|v|*v==&old_json).count()==1)||
 !targets.as_array().is_some_and(|a|a.iter().filter(|v|*v==&new_json).count()==1){return Err("Mapped manifests absent from batch".into());}
 let old:SignedManifest=serde_json::from_value(old_json.clone())?;
 let new:SignedManifest=serde_json::from_value(new_json.clone())?;
 if old_slot>=old.manifest.profile.k||slot>=new.manifest.profile.k{return Err("Mapped parity slot is not a data chunk".into());}
 let expected=expected_receipt(&old,vault,old_stripe,u64::try_from(old_generation)?,old_slot,key)?;
 expected_receipt(&new,vault,&target,u64::try_from(generation)?,slot,key)?;
 let length=old.manifest.shards[old_slot].length;
 if length!=new.manifest.shards[slot].length||length>expected.bytes||expected.bytes>16*1024*1024{return Err("Mapped logical length mismatch".into());}
 let target_lease=authorize_read(db,reader,vault,&target,target_token,generation)?;
 let mut data=read_local(db,reader,vault,&target,target_token,generation,slot,key_id,key,store)?;
 if data.len()<length{return Err("Mapped ciphertext truncated".into());}
 data.truncate(length);data.resize(expected.bytes,0);
 if digest(&data)!=expected.sha256{return Err("Mapped ciphertext differs from original signed digest".into());}
 let check=db.query_one(mapping_sql,&[&vault,&old_stripe,&old_generation,&os])?;
 if check.get::<_,String>(0)!=target||check.get::<_,i64>(1)!=generation||usize::try_from(check.get::<_,i32>(2))?!=slot||
 check.get::<_,String>(3)!=batch||check.get::<_,Value>(4)!=mapping||check.get::<_,Value>(5)!=sources||check.get::<_,Value>(6)!=targets||
 check.get::<_,Value>(8)!=old_json||check.get::<_,Value>(9)!=new_json||[7,10,11].iter().any(|i|check.get::<_,String>(*i)!=key_id){
 return Err("Mapped catalog changed during read".into());}
 if authorize_read(db,reader,vault,old_stripe,old_token,old_generation)?!=source_lease||
 authorize_read(db,reader,vault,&target,target_token,generation)?!=target_lease{return Err("Mapped lease changed during read".into());}
 data.truncate(length);Ok(data)
}
