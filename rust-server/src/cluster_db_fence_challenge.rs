//! Durable one-shot external fence evidence claims. No promotion or STONITH.
//! Authoritative current primary is required; this schema is not a consensus
//! service and cannot authorize failover if the primary is unreachable.
use super::{Authority,Res,load,require_sync,primary_identity};
use multi_backup_core::cluster_database_ha::{Policy,Replica,fence_evidence::{FenceEvidence,Expected}};
use postgres::{Client,Transaction};
use rand::{rngs::OsRng,RngCore};
use std::collections::BTreeSet;
use sha2::{Digest,Sha256};
pub const SCHEMA:&str=r#"
-- Provisioned by the external-fencer trust administrator out of band.
-- No challenge/API caller can create or rotate this trust binding.
CREATE TABLE IF NOT EXISTS mb_db_external_fencers(
 cluster_id text NOT NULL,old_primary text NOT NULL,fencer text NOT NULL,
 public_key bytea NOT NULL CHECK(octet_length(public_key)=32),
 enabled boolean NOT NULL DEFAULT false,
 PRIMARY KEY(cluster_id,old_primary,fencer)
);
CREATE TABLE IF NOT EXISTS mb_db_fence_challenges(
 challenge text PRIMARY KEY CHECK(length(challenge)=64),
 cluster_id text NOT NULL,epoch bigint NOT NULL CHECK(epoch>0),
 registry_revision bigint NOT NULL,policy_revision bigint NOT NULL,
 actor text NOT NULL,old_primary text NOT NULL,old_boot text NOT NULL,
 candidate text NOT NULL,fencer text NOT NULL,external_key_sha256 text NOT NULL CHECK(length(external_key_sha256)=64),
 database_json jsonb NOT NULL,durable_lsn text NOT NULL,
 expires_at timestamptz NOT NULL,
 consumed_at timestamptz,evidence_sha256 text,
 CHECK(old_primary<>candidate),
 CHECK((consumed_at IS NULL)=(evidence_sha256 IS NULL))
);
"#;
fn begin(db:&mut Client)->Res<Transaction<'_>>{let mut tx=db.transaction()?;tx.batch_execute("SET LOCAL synchronous_commit='remote_apply'; SET LOCAL statement_timeout='30s'; SET LOCAL lock_timeout='10s'")?;Ok(tx)}
fn digest(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn ident(s:&str)->bool{!s.is_empty()&&s.len()<=128&&s!="."&&s!=".."&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
pub struct Target<'a>{pub old_primary:&'a str,pub old_boot:&'a str,pub candidate:&'a str,pub fencer:&'a str,pub external_key:&'a [u8;32]}
fn validate_target(t:&Target<'_>)->Res<()>{
 if ![t.old_primary,t.old_boot,t.candidate,t.fencer].iter().all(|v|ident(v))||t.old_primary==t.candidate||
 t.fencer==t.old_primary||t.fencer==t.candidate||t.external_key.iter().all(|x|*x==0){return Err("Invalid independent fencing target".into());}Ok(())
}
fn peer_keys(tx:&mut Transaction<'_>,epoch:i64)->Res<BTreeSet<[u8;32]>>{
 let rows=tx.query("SELECT public_key FROM mb_peer_enrolled WHERE epoch=$1 AND admitted FOR SHARE",&[&epoch])?;
 if rows.is_empty()||rows.len()>4096{return Err("Current peer trust inventory required".into());}
 rows.into_iter().map(|r|r.get::<_,Vec<u8>>(0).try_into().map_err(|_|"Invalid peer key".into())).collect()
}
fn trust(tx:&mut Transaction<'_>,a:Authority<'_>,t:&Target<'_>)->Res<()>{
 let row=tx.query_opt("SELECT public_key,enabled FROM mb_db_external_fencers WHERE cluster_id=$1 AND old_primary=$2 AND fencer=$3 FOR SHARE",&[&a.cluster,&t.old_primary,&t.fencer])?.ok_or("Independent fencer not provisioned")?;
 let key:Vec<u8>=row.get(0);
 if !row.get::<_,bool>(1)||key.as_slice()!=t.external_key.as_slice()||peer_keys(tx,a.epoch)?.contains(t.external_key){
  return Err("External fencer trust revoked or key differs".into());
 }Ok(())
}
pub fn issue(db:&mut Client,a:Authority<'_>,t:&Target<'_>,policy:&Policy)->Res<String>{
 validate_target(t)?;let mut tx=begin(db)?;let state=load(&mut tx,a)?;require_sync(&mut tx,state.sync)?;
 if !state.managed||!state.registry.servers.contains_key(t.old_primary)||!state.registry.servers.contains_key(t.candidate)||
 state.registry.servers.contains_key(t.fencer)||policy.synchronous_standbys!=state.sync||primary_identity(&mut tx)?!=policy.expected||
 peer_keys(&mut tx,a.epoch)?.contains(t.external_key){return Err("Independent current managed fencing target required".into());}
 trust(&mut tx,a,t)?;
 let boot=tx.query_one("SELECT boot_id FROM mb_peer_enrolled WHERE node=$1 AND epoch=$2 AND admitted FOR SHARE",&[&t.old_primary,&a.epoch])?.get::<_,String>(0);
 if boot!=t.old_boot{return Err("Old primary boot differs".into());}
 let outstanding:i64=tx.query_one("SELECT count(*) FROM mb_db_fence_challenges WHERE cluster_id=$1 AND epoch=$2 AND consumed_at IS NULL AND expires_at>clock_timestamp()",&[&a.cluster,&a.epoch])?.get(0);
 if outstanding>=128{return Err("Too many outstanding fencing challenges".into());}
 let mut entropy=[0u8;32];OsRng.fill_bytes(&mut entropy);let challenge=hex::encode(entropy);
 tx.execute("INSERT INTO mb_db_fence_challenges(challenge,cluster_id,epoch,registry_revision,policy_revision,actor,old_primary,old_boot,candidate,fencer,external_key_sha256,database_json,durable_lsn,expires_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,clock_timestamp()+interval '60 seconds')",
 &[&challenge,&a.cluster,&a.epoch,&i64::try_from(state.registry.revision)?,&i64::try_from(state.policy.revision)?,&a.actor,&t.old_primary,&t.old_boot,&t.candidate,&t.fencer,&digest(t.external_key),&serde_json::to_value(&policy.expected)?,&policy.durable_lsn.to_string()])?;
 let required=i32::try_from(state.sync)?;tx.commit()?;super::super::reconcile::confirm_replay(db,required)?;
 let mut check=begin(db)?;let s=load(&mut check,a)?;require_sync(&mut check,s.sync)?;
 trust(&mut check,a,t)?;
 let active=check.query_one("SELECT consumed_at IS NULL AND expires_at>clock_timestamp() AND registry_revision=$2 AND policy_revision=$3 FROM mb_db_fence_challenges WHERE challenge=$1",&[&challenge,&i64::try_from(s.registry.revision)?,&i64::try_from(s.policy.revision)?])?.get::<_,bool>(0);
 if !active{return Err("Challenge no longer current".into());}check.commit()?;Ok(challenge)
}
/// Consume once after exact independent signature check. Return is a
/// recorded evidence receipt ONLY; it does not permit promotion.
pub fn consume(db:&mut Client,a:Authority<'_>,t:&Target<'_>,policy:&Policy,replica:&Replica,e:&FenceEvidence)->Res<()>{
 validate_target(t)?;let mut tx=begin(db)?;let s=load(&mut tx,a)?;require_sync(&mut tx,s.sync)?;
 if !s.managed||policy.synchronous_standbys!=s.sync||primary_identity(&mut tx)?!=policy.expected||
 !s.registry.servers.contains_key(t.old_primary)||!s.registry.servers.contains_key(t.candidate)||s.registry.servers.contains_key(t.fencer){
  return Err("Current managed fencing target required".into());
 }
 trust(&mut tx,a,t)?;
 let row=tx.query_one("SELECT cluster_id,epoch,registry_revision,policy_revision,actor,old_primary,old_boot,candidate,fencer,external_key_sha256,database_json,durable_lsn,consumed_at IS NULL AND expires_at>clock_timestamp(),floor(extract(epoch FROM clock_timestamp()))::bigint FROM mb_db_fence_challenges WHERE challenge=$1 FOR UPDATE",&[&e.challenge])?;
 if row.get::<_,String>(0)!=a.cluster||row.get::<_,i64>(1)!=a.epoch||row.get::<_,i64>(2)!=i64::try_from(s.registry.revision)?||
 row.get::<_,i64>(3)!=i64::try_from(s.policy.revision)?||row.get::<_,String>(4)!=a.actor||row.get::<_,String>(5)!=t.old_primary||
 row.get::<_,String>(6)!=t.old_boot||row.get::<_,String>(7)!=t.candidate||row.get::<_,String>(8)!=t.fencer||
 row.get::<_,String>(9)!=digest(t.external_key)||row.get::<_,serde_json::Value>(10)!=serde_json::to_value(&policy.expected)?||
 row.get::<_,String>(11)!=policy.durable_lsn.to_string()||!row.get::<_,bool>(12){return Err("Stale, consumed or mismatched challenge".into());}
 let boot=tx.query_one("SELECT boot_id FROM mb_peer_enrolled WHERE node=$1 AND epoch=$2 AND admitted FOR SHARE",&[&t.old_primary,&a.epoch])?.get::<_,String>(0);
 if boot!=t.old_boot{return Err("Old primary boot changed".into());}
 let keys=peer_keys(&mut tx,a.epoch)?;
 e.verify(&Expected{cluster:a.cluster,epoch:u64::try_from(a.epoch)?,old_primary:t.old_primary,old_boot:t.old_boot,candidate:t.candidate,challenge:&e.challenge,fencer:t.fencer,external_key:t.external_key,peer_keys:&keys},policy,replica,u64::try_from(row.get::<_,i64>(13))?)?;
 let sha=digest(&serde_json::to_vec(e)?);
 let n=tx.execute("UPDATE mb_db_fence_challenges SET consumed_at=clock_timestamp(),evidence_sha256=$2 WHERE challenge=$1 AND consumed_at IS NULL AND expires_at>clock_timestamp()",&[&e.challenge,&sha])?;
 if n!=1{return Err("Challenge consumption failed".into());}
 let required=i32::try_from(s.sync)?;tx.commit()?;super::super::reconcile::confirm_replay(db,required)?;
 let mut check=begin(db)?;let state=load(&mut check,a)?;require_sync(&mut check,state.sync)?;
 trust(&mut check,a,t)?;
 let matched=check.query_one("SELECT consumed_at IS NOT NULL AND evidence_sha256=$2 AND registry_revision=$3 AND policy_revision=$4 AND epoch=$5 FROM mb_db_fence_challenges WHERE challenge=$1",&[&e.challenge,&sha,&i64::try_from(state.registry.revision)?,&i64::try_from(state.policy.revision)?,&a.epoch])?.get::<_,bool>(0);
 if !matched{return Err("Fence receipt requires authoritative reconciliation".into());}check.commit()?;Ok(())
}
