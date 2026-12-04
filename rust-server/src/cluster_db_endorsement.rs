//! Signed peer endorsement of a durable managed-DB placement intent.
//! Advisory review only: NOT a consensus election, fence, promotion
//! permission, or proof of a node having stopped. No external mutation.
use super::{Authority,Res,load,require_sync};
use multi_backup_core::cluster_transport::{Channel,PeerEnvelope,PeerTrust};
use postgres::{Client,Transaction};
use serde::{Deserialize,Serialize};
use serde_json::Value;
use sha2::{Digest,Sha256};
use uuid::Uuid;
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vote{pub intent_id:String,pub plan_sha256:String}
#[derive(Clone,Debug,Serialize,PartialEq,Eq)]
pub struct Review{
 pub intent_id:String,pub plan_sha256:String,pub majority:usize,pub endorsers:Vec<String>,pub majority_observed:bool,
 pub execution_authorized:bool,
}
fn now(tx:&mut Transaction<'_>)->Res<u64>{
 let n:i64=tx.query_one("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint",&[])?.get(0);
 Ok(u64::try_from(n)?)
}
struct Current{
 cluster:String,epoch:i64,primary:String,sha:String,required:i32,members:std::collections::BTreeSet<String>,
}
fn current(tx:&mut Transaction<'_>,authority:Authority<'_>,intent:Uuid)->Res<Current>{
 let state=load(tx,authority)?;require_sync(tx,state.sync)?;
 if !state.managed{return Err("Managed policy required".into());}
 let id=intent.to_string();
 let row=tx.query_one("SELECT cluster_id,epoch,registry_revision,policy_revision,actor,primary_node,plan,withdrawn_at IS NOT NULL FROM mb_managed_db_placement_intents WHERE intent_id=$1 FOR SHARE",&[&id])?;
 let cluster:String=row.get(0);let epoch:i64=row.get(1);let rr:i64=row.get(2);let pr:i64=row.get(3);let actor:String=row.get(4);let primary:String=row.get(5);let plan:Value=row.get(6);
 if row.get::<_,bool>(7)||cluster!=authority.cluster||epoch!=authority.epoch||
 rr!=i64::try_from(state.registry.revision)?||pr!=i64::try_from(state.policy.revision)?||
 !state.registry.control(&actor,multi_backup_core::cluster_access::ControlAction::ManageCluster,None)||
 !state.registry.servers.contains_key(&primary){return Err("Current unwithdrawn exact placement intent required".into());}
 // The digest binds all authority/revision/primary/plan data, not just
 // a caller-provided node ID or an arbitrary request body.
 let sha=hex::encode(Sha256::digest(serde_json::to_vec(&("multi-backup/db-placement-review/v1",&id,&cluster,epoch,rr,pr,&actor,&primary,&plan))?));
 let ctl=tx.query_one("SELECT cluster_id,epoch,sync_required FROM mb_peer_control WHERE singleton FOR SHARE",&[])?;
 if ctl.get::<_,String>(0)!=cluster||ctl.get::<_,i64>(1)!=epoch||ctl.get::<_,i32>(2)!=i32::try_from(state.sync)?{
 return Err("Peer enrollment authority differs from managed DB policy".into());}
 Ok(Current{cluster,epoch,primary,sha,required:i32::try_from(state.sync)?,members:state.registry.servers.keys().cloned().collect()})
}
fn verified(tx:&mut Transaction<'_>,c:&Current,e:&PeerEnvelope,actual:&str,body:&[u8],clock:u64)->Res<()>{
 if e.recipient!=c.primary||e.sender==c.primary||!c.members.contains(&e.sender){return Err("Nonmember or self endorsement".into());}
 let rows=tx.query("SELECT node,boot_id,epoch,public_key,cert_sha256,admitted FROM mb_peer_enrolled WHERE node IN ($1,$2) ORDER BY node FOR SHARE",&[&e.sender,&e.recipient])?;
 if rows.len()!=2||rows.iter().any(|r|!r.get::<_,bool>(5)||r.get::<_,i64>(2)!=c.epoch){return Err("Current admitted peer required".into());}
 let r=rows.iter().find(|r|r.get::<_,String>(0)==e.sender).ok_or("Unknown endorser")?;
 let key:[u8;32]=r.get::<_,Vec<u8>>(3).try_into().map_err(|_|"Invalid enrolled peer key")?;
 let boot:String=r.get(1);let cert:String=r.get(4);
 let trust=PeerTrust{cluster:&c.cluster,sender:&e.sender,recipient:&c.primary,boot_id:&boot,epoch:u64::try_from(c.epoch)?,public_key:&key,certificate_sha256:&cert};
 e.verify(&trust,actual,Channel::Control,body,clock)
}
fn review_locked(tx:&mut Transaction<'_>,c:&Current,intent:Uuid)->Res<Review>{
 let body=serde_json::to_vec(&Vote{intent_id:intent.to_string(),plan_sha256:c.sha.clone()})?;
 let clock=now(tx)?;let id=intent.to_string();let mut endorsers=Vec::new();
 let rows=tx.query("SELECT node,envelope,cert_sha256,plan_sha256 FROM mb_managed_db_intent_endorsements WHERE intent_id=$1 ORDER BY node FOR SHARE",&[&id])?;
 if rows.len()>4096{return Err("Too many placement endorsements".into());}
 for row in rows{
 let node:String=row.get(0);let envelope:PeerEnvelope=serde_json::from_value(row.get(1))?;let pin:String=row.get(2);
 if node!=envelope.sender||row.get::<_,String>(3)!=c.sha{ return Err("Stored endorsement identity mismatch".into());}
 // A revoked, restarted, expired or no-longer-admitted peer is not counted.
 if verified(tx,c,&envelope,&pin,&body,clock).is_ok(){endorsers.push(node);}
 }
 let majority=c.members.len()/2+1;
 Ok(Review{intent_id:id,plan_sha256:c.sha.clone(),majority,majority_observed:endorsers.len()>=majority,endorsers,execution_authorized:false})
}
/// Current admin review only. The caller must authenticate the administrator
/// independently; no unauthenticated route and no execution authorization.
pub fn review(db:&mut Client,a:Authority<'_>,intent:Uuid)->Res<Review>{
 let mut tx=db.transaction()?;tx.batch_execute("SET LOCAL statement_timeout='30s'; SET LOCAL lock_timeout='10s'")?;
 let c=current(&mut tx,a,intent)?;let result=review_locked(&mut tx,&c,intent)?;tx.commit()?;Ok(result)
}
/// The adapter must supply the actual certificate pin from its verified TLS
/// handshake; caller may not use a raw request header. Sequence monotonic
/// per sender/recipient/epoch across all intent endorsements. Retain the
/// latest signed review per node, not an unbounded approval history.
pub fn endorse(db:&mut Client,local:&str,actual_cert:&str,e:&PeerEnvelope,vote:&Vote)->Res<Review>{
 let mut tx=db.transaction()?;tx.batch_execute("SET LOCAL synchronous_commit='remote_apply'; SET LOCAL statement_timeout='30s'; SET LOCAL lock_timeout='10s'")?;
 let intent=Uuid::parse_str(&vote.intent_id)?;
 let id=intent.to_string();if id!=vote.intent_id{return Err("Canonical intent UUID required".into());}
 // Read immutable intent actor first; current() obtains the policy lock
 // before the intent/enrollment locks and checks the actor still has rights.
 let row=tx.query_one("SELECT cluster_id,epoch,actor FROM mb_managed_db_placement_intents WHERE intent_id=$1",&[&id])?;
 let cluster:String=row.get(0);let epoch:i64=row.get(1);let actor:String=row.get(2);
 let a=Authority{cluster:&cluster,actor:&actor,epoch};
 let c=current(&mut tx,a,intent)?;
 if local!=c.primary||vote.plan_sha256!=c.sha{return Err("Placement endorsement digest or recipient mismatch".into());}
 let body=serde_json::to_vec(vote)?;
 let clock=now(&mut tx)?;verified(&mut tx,&c,e,actual_cert,&body,clock)?;
 let seq=i64::try_from(e.sequence)?;
 let changed=tx.execute("INSERT INTO mb_managed_db_endorsement_cursor(sender,recipient,epoch,sequence) VALUES($1,$2,$3,$4)
 ON CONFLICT(sender,recipient,epoch) DO UPDATE SET sequence=EXCLUDED.sequence WHERE mb_managed_db_endorsement_cursor.sequence<EXCLUDED.sequence",&[&e.sender,&e.recipient,&epoch,&seq])?;
 if changed!=1{return Err("Replayed placement endorsement".into());}
 let raw=serde_json::to_value(e)?;
 tx.execute("INSERT INTO mb_managed_db_intent_endorsements(intent_id,node,plan_sha256,envelope,cert_sha256)
 VALUES($1,$2,$3,$4,$5) ON CONFLICT(intent_id,node) DO UPDATE SET envelope=EXCLUDED.envelope,cert_sha256=EXCLUDED.cert_sha256,received_at=clock_timestamp()
 WHERE mb_managed_db_intent_endorsements.plan_sha256=EXCLUDED.plan_sha256",&[&id,&e.sender,&c.sha,&raw,&actual_cert])?;
 let result=review_locked(&mut tx,&c,intent)?;
 if !result.endorsers.contains(&e.sender){return Err("Endorsement did not remain current".into());}
 tx.commit()?;super::super::reconcile::confirm_replay(db,c.required)?;
 let current=review(db,a,intent)?;
 if !current.endorsers.contains(&e.sender)||current.plan_sha256!=c.sha{return Err("Endorsement authority changed before acknowledgement".into());}
 Ok(current)
}
