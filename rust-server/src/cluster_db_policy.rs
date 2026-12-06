//! Durable managed PostgreSQL copy-policy candidate. No public route:
//! caller MUST authenticate the immutable principal, obtain the current
//! fenced epoch and own the authoritative primary connection.
use multi_backup_core::{cluster_access::{ControlAction,Registry},cluster_database_ha::{CopyPolicy,Identity,Policy,PlacementNode,PlacementPlan,plan_copies}};
use std::collections::{BTreeMap,BTreeSet};
use postgres::{Client,Transaction};
use serde::Serialize;
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
/// Explicit installation in the isolated authoritative controller schema.
/// Future membership publication must update this row transactionally.
pub const SCHEMA:&str=r#"
CREATE TABLE IF NOT EXISTS mb_managed_db_policy(
 singleton boolean PRIMARY KEY CHECK(singleton),
 cluster_id text NOT NULL,
 epoch bigint NOT NULL CHECK(epoch>0),
 registry_json jsonb NOT NULL,
 registry_revision bigint NOT NULL CHECK(registry_revision>0),
 policy_revision bigint NOT NULL CHECK(policy_revision>0),
 desired_total integer NOT NULL CHECK(desired_total BETWEEN 3 AND 4096),
 sync_required integer NOT NULL CHECK(sync_required BETWEEN 1 AND 16),
 managed boolean NOT NULL,
 CHECK(sync_required < desired_total)
);
CREATE TABLE IF NOT EXISTS mb_managed_db_policy_audit(
 policy_revision bigint PRIMARY KEY CHECK(policy_revision>1),
 registry_revision bigint NOT NULL CHECK(registry_revision>0),
 epoch bigint NOT NULL CHECK(epoch>0),
 actor text NOT NULL,
 old_total integer NOT NULL CHECK(old_total BETWEEN 3 AND 4096),
 new_total integer NOT NULL CHECK(new_total BETWEEN 3 AND 4096),
 changed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 CHECK(old_total<>new_total)
);
CREATE TABLE IF NOT EXISTS mb_managed_db_placement_intents(
 intent_id text PRIMARY KEY CHECK(length(intent_id)=36),
 cluster_id text NOT NULL,epoch bigint NOT NULL CHECK(epoch>0),
 registry_revision bigint NOT NULL CHECK(registry_revision>0),
 policy_revision bigint NOT NULL CHECK(policy_revision>0),
 actor text NOT NULL,primary_node text NOT NULL,plan jsonb NOT NULL,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(cluster_id,epoch,registry_revision,policy_revision,intent_id)
);
ALTER TABLE mb_managed_db_placement_intents ADD COLUMN IF NOT EXISTS withdrawn_at timestamptz;
ALTER TABLE mb_managed_db_placement_intents ADD COLUMN IF NOT EXISTS withdrawn_by text;
CREATE TABLE IF NOT EXISTS mb_managed_db_intent_endorsements(
 intent_id text NOT NULL REFERENCES mb_managed_db_placement_intents(intent_id),
 node text NOT NULL,plan_sha256 text NOT NULL CHECK(length(plan_sha256)=64),
 envelope jsonb NOT NULL,cert_sha256 text NOT NULL CHECK(length(cert_sha256)=64),
 received_at timestamptz NOT NULL DEFAULT clock_timestamp(),PRIMARY KEY(intent_id,node)
);
CREATE TABLE IF NOT EXISTS mb_managed_db_endorsement_cursor(
 sender text NOT NULL,recipient text NOT NULL,epoch bigint NOT NULL CHECK(epoch>0),
 sequence bigint NOT NULL CHECK(sequence>0),PRIMARY KEY(sender,recipient,epoch),CHECK(sender<>recipient)
);
"#;
#[path="cluster_db_endorsement.rs"]
pub mod endorsement;
#[path="cluster_db_fence_challenge.rs"]
pub mod fence_challenge;
#[derive(Clone,Copy)]
pub struct Authority<'a>{pub cluster:&'a str,pub actor:&'a str,pub epoch:i64}
#[derive(Clone,Debug,PartialEq,Eq,Serialize)]
pub struct View{
 pub registry_revision:u64,pub policy_revision:u64,pub desired_total:usize,
 pub standby_count:usize,pub max_total:usize,pub sync_required:usize,
 pub managed:bool,pub membership_shortage:bool,
}
struct State{registry:Registry,policy:CopyPolicy,sync:usize,managed:bool}
impl State{
 fn view(&self)->View{
    View{registry_revision:self.registry.revision,policy_revision:self.policy.revision,
        desired_total:self.policy.total_copies,standby_count:self.policy.total_copies-1,
        max_total:self.registry.servers.len(),sync_required:self.sync,managed:self.managed,
        membership_shortage:self.policy.total_copies>self.registry.servers.len()}
 }
}
fn load(tx:&mut Transaction<'_>,authority:Authority<'_>)->Res<State>{
 if authority.epoch<=0||authority.cluster.is_empty(){return Err("Current authenticated controller authority required".into());}
 // FOR UPDATE serializes competing changes and fails on read-only standby.
 let r=tx.query_one("SELECT cluster_id,epoch,registry_json,registry_revision,policy_revision,desired_total,sync_required,managed FROM mb_managed_db_policy WHERE singleton FOR UPDATE",&[])?;
 let registry:Registry=serde_json::from_value(r.get(2))?;
 registry.validate()?;
 let revision=u64::try_from(r.get::<_,i64>(3))?;
 if r.get::<_,String>(0)!=authority.cluster||registry.cluster_id!=authority.cluster||
    r.get::<_,i64>(1)!=authority.epoch||registry.revision!=revision||
    !registry.control(authority.actor,ControlAction::ManageCluster,None){
    return Err("Current cluster administrator and matching epoch required".into());
 }
 let policy=CopyPolicy{revision:u64::try_from(r.get::<_,i64>(4))?,total_copies:usize::try_from(r.get::<_,i32>(5))?};
 let sync=usize::try_from(r.get::<_,i32>(6))?;
 if policy.revision==0||!(3..=4096).contains(&policy.total_copies)||sync==0||sync>16||sync>=policy.total_copies{
    return Err("Invalid stored copy policy".into());
 }
 Ok(State{registry,policy,sync,managed:r.get(7)})
}
fn require_sync(tx:&mut Transaction<'_>,required:usize)->Res<()>{
 let r=tx.query_one("SELECT pg_is_in_recovery(),current_setting('synchronous_standby_names'),
   (SELECT count(DISTINCT NULLIF(application_name,'')) FROM pg_stat_replication r JOIN pg_stat_ssl s USING(pid) WHERE r.state='streaming' AND s.ssl AND r.sync_state IN ('sync','quorum'))",&[])?;
 if r.get::<_,bool>(0)||r.get::<_,String>(1).trim().is_empty()||usize::try_from(r.get::<_,i64>(2))?<required{
    return Err("Synchronous database protection unavailable".into());
 }
 Ok(())
}
/// Future common settings view; actual placement comes from the controller.
pub fn view(db:&mut Client,authority:Authority<'_>)->Res<View>{
 let mut tx=db.transaction()?;
 tx.batch_execute("SET LOCAL statement_timeout='30s'; SET LOCAL lock_timeout='10s'")?;
 let v=load(&mut tx,authority)?.view();tx.commit()?;Ok(v)
}
/// Query actual primary control-file identity. Requires trusted DB connection.
/// Never infer physical identity from replication application name.
fn primary_identity(tx:&mut Transaction<'_>)->Res<Identity>{
 let row=tx.query_one("SELECT (pg_control_system()).system_identifier::text,current_setting('server_version_num')::integer/10000,(pg_control_checkpoint()).timeline_id,pg_is_in_recovery()",&[])?;
 if row.get::<_,bool>(3){return Err("Authoritative primary required".into());}
 Ok(Identity{system_identifier:row.get::<_,String>(0).parse()?,major:u16::try_from(row.get::<_,i32>(1))?,timeline:u32::try_from(row.get::<_,i32>(2))?})
}
/// Administrator-only live status projection, using independently trusted
/// node-to-application bindings. An application name is not an identity proof.
/// This is observation only: no automatic changes or fencing claims.
#[derive(Clone,Debug,Serialize)]
pub struct LiveReplica{pub node:String,pub application:String,pub streaming:bool,pub synchronous:bool,pub tls:bool,pub replay_lsn:Option<u64>,pub lag_bytes:Option<u64>}
#[derive(Clone,Debug,Serialize)]
pub struct LiveStatus{pub settings:View,pub primary:Identity,pub replicas:Vec<LiveReplica>,pub unmapped_connections:usize,pub synchronous_healthy:usize,pub ready_for_policy:bool}
pub fn live_status(db:&mut Client,a:Authority<'_>,primary:&str,apps:&BTreeMap<String,String>)->Res<LiveStatus>{
 let mut tx=db.transaction()?;tx.batch_execute("SET LOCAL statement_timeout='30s'; SET LOCAL lock_timeout='10s'")?;
 let state=load(&mut tx,a)?;
 if !state.registry.servers.contains_key(primary)||apps.len()>4096{return Err("Current primary and bounded trusted mapping required".into());}
 let mut names=BTreeMap::new();
 for(node,app)in apps{
  if node==primary||!state.registry.servers.contains_key(node)||app.is_empty()||app.len()>63||names.insert(app.as_str(),node.as_str()).is_some(){return Err("Invalid trusted replica mapping".into());}
 }
 let identity=primary_identity(&mut tx)?;
 let rows=tx.query("SELECT r.application_name,r.state,r.sync_state,COALESCE(s.ssl,false),(r.replay_lsn-'0/0'::pg_lsn)::text,CASE WHEN r.replay_lsn IS NULL THEN NULL ELSE GREATEST(0,pg_current_wal_lsn()-r.replay_lsn)::text END FROM pg_stat_replication r LEFT JOIN pg_stat_ssl s USING(pid) ORDER BY r.application_name",&[])?;
 if rows.len()>4096{return Err("Too many observed replica connections".into());}
 let mut seen=BTreeSet::new();let mut replicas=Vec::new();let mut unknown=0usize;
 for row in rows{
  let app:String=row.get(0);
  let Some(node)=names.get(app.as_str())else{unknown+=1;continue};
  if !seen.insert(app.clone()){return Err("Ambiguous observed application identity".into());}
  let lsn:Option<String>=row.get(4);let lag:Option<String>=row.get(5);
  replicas.push(LiveReplica{node:(*node).to_owned(),application:app,streaming:row.get::<_,String>(1)=="streaming",synchronous:matches!(row.get::<_,String>(2).as_str(),"sync"|"quorum"),tls:row.get(3),replay_lsn:lsn.map(|x|x.parse::<u64>()).transpose()?,lag_bytes:lag.map(|x|x.parse::<u64>()).transpose()?});
 }
 // Include missing mapped nodes so a UI cannot mistake absence for health.
 for(node,app)in apps{if !seen.contains(app){replicas.push(LiveReplica{node:node.clone(),application:app.clone(),streaming:false,synchronous:false,tls:false,replay_lsn:None,lag_bytes:None});}}
 replicas.sort_by(|x,y|x.node.cmp(&y.node));
 let healthy=replicas.iter().filter(|r|r.streaming&&r.synchronous&&r.tls&&r.replay_lsn.is_some()).count();
 let ready=unknown==0&&healthy>=state.sync&&!state.view().membership_shortage&&replicas.iter().filter(|r|r.streaming&&r.tls&&r.replay_lsn.is_some()).count()>=state.policy.total_copies-1;
 let settings=state.view();tx.commit()?;
 Ok(LiveStatus{settings,primary:identity,replicas,unmapped_connections:unknown,synchronous_healthy:healthy,ready_for_policy:ready})
}
/// Revision-bound read-only preview. The controller must authenticate each
/// observation and node-to-application mapping independently; application
/// names alone are NOT peer authentication. No caller-supplied HTTP inputs,
/// no changes to membership, PG configuration, storage or replica state.
#[derive(Clone,Debug,Serialize)]
pub struct PlacementPreview{pub settings:View,pub plan:PlacementPlan}
pub fn preview_placement(db:&mut Client,authority:Authority<'_>,registry_revision:u64,policy_revision:u64,
    primary:&str,policy:&Policy,observations:&[PlacementNode],trusted_apps:&BTreeMap<String,String>)->Res<PlacementPreview>{
 let mut tx=db.transaction()?;
 tx.batch_execute("SET LOCAL statement_timeout='30s'; SET LOCAL lock_timeout='10s'")?;
 let state=load(&mut tx,authority)?;
 if !state.managed||registry_revision!=state.registry.revision||policy_revision!=state.policy.revision||
    policy.synchronous_standbys!=state.sync{return Err("Current managed policy and registry revisions required".into());}
 require_sync(&mut tx,state.sync)?;
 if primary_identity(&mut tx)?!=policy.expected{return Err("Primary database identity or timeline mismatch".into());}
 if trusted_apps.len()>4096{return Err("Too many trusted application mappings".into());}
 let mut names=BTreeSet::new();
 for (node,app) in trusted_apps{
    if node==primary||!state.registry.servers.contains_key(node)||app.is_empty()||app.len()>63||
       !names.insert(app.as_str())||!observations.iter().any(|o|o.node==*node&&o.existing_standby){
        return Err("Invalid or ambiguous trusted replication application mapping".into());
    }
 }
 let rows=tx.query("SELECT r.application_name,(r.replay_lsn-'0/0'::pg_lsn)::text,COALESCE(s.ssl,false) FROM pg_stat_replication r LEFT JOIN pg_stat_ssl s USING(pid) WHERE r.state='streaming' AND r.sync_state IN ('sync','quorum')",&[])?;
 let mut live=BTreeMap::new();
 for row in rows{
    let name:String=row.get(0);let lsn:Option<String>=row.get(1);
    let replay=lsn.ok_or("Missing synchronous replay LSN")?.parse::<u64>()?;
    if name.is_empty()||!row.get::<_,bool>(2)||live.insert(name,replay).is_some(){return Err("Ambiguous or non-TLS synchronous application".into());}
 }
 if live.keys().any(|app|!names.contains(app.as_str())){return Err("Unmapped synchronous peer: placement blocked".into());}
 let sync_nodes=trusted_apps.iter().filter(|(_,app)|live.get(*app).is_some_and(|lsn|*lsn>=policy.durable_lsn)).map(|(node,_)|node.clone()).collect::<BTreeSet<_>>();
 for o in observations{
    if let Some(app)=trusted_apps.get(&o.node){
        if let (Some(observed),Some(actual))=(o.replica.as_ref(),live.get(app)){
            if observed.replay_lsn>*actual{return Err("Claimed replica replay exceeds actual primary observation".into());}
        }
    }
 }
 if sync_nodes.len()<state.sync{return Err("Trusted synchronous peer mapping incomplete".into());}
 let plan=plan_copies(&state.policy,&state.registry,policy,primary,observations,&sync_nodes)?;
 let settings=state.view();tx.commit()?;Ok(PlacementPreview{settings,plan})
}
/// Persist an explicitly requested, revision-bound *plan*, not permission
/// to execute a seed, stop or promote command. No external mutation. A
/// future controller must re-observe actual identity/fencing and quorum
/// before every side effect. A lost ACK requires a fresh authoritative read.
pub fn record_intent(db:&mut Client,authority:Authority<'_>,intent:uuid::Uuid,
 registry_revision:u64,policy_revision:u64,primary:&str,policy:&Policy,
 observations:&[PlacementNode],trusted_apps:&BTreeMap<String,String>)->Res<PlacementPreview>{
 let preview=preview_placement(db,authority,registry_revision,policy_revision,primary,policy,observations,trusted_apps)?;
 if preview.plan.blocked.is_some(){return Err("Blocked placement plan cannot become an intent".into());}
 let raw=serde_json::to_value(&preview.plan)?;
 let token=intent.to_string();let rr=i64::try_from(registry_revision)?;let pr=i64::try_from(policy_revision)?;
 let mut tx=db.transaction()?;
 tx.batch_execute("SET LOCAL synchronous_commit='remote_apply'; SET LOCAL statement_timeout='30s'; SET LOCAL lock_timeout='10s'")?;
 let state=load(&mut tx,authority)?;
 if !state.managed||state.view()!=preview.settings||state.sync!=policy.synchronous_standbys||primary_identity(&mut tx)?!=policy.expected{
    return Err("Placement policy changed before durable intent".into());
 }
 require_sync(&mut tx,state.sync)?;
 tx.execute("INSERT INTO mb_managed_db_placement_intents(intent_id,cluster_id,epoch,registry_revision,policy_revision,actor,primary_node,plan)
 VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT(intent_id) DO NOTHING",&[&token,&authority.cluster,&authority.epoch,&rr,&pr,&authority.actor,&primary,&raw])?;
 let row=tx.query_one("SELECT cluster_id,epoch,registry_revision,policy_revision,actor,primary_node,plan,withdrawn_at IS NOT NULL FROM mb_managed_db_placement_intents WHERE intent_id=$1 FOR SHARE",&[&token])?;
 if row.get::<_,String>(0)!=authority.cluster||row.get::<_,i64>(1)!=authority.epoch||row.get::<_,i64>(2)!=rr||row.get::<_,i64>(3)!=pr||
 row.get::<_,String>(4)!=authority.actor||row.get::<_,String>(5)!=primary||row.get::<_,serde_json::Value>(6)!=raw||row.get::<_,bool>(7){return Err("Conflicting or withdrawn placement intent".into());}
 let required=i32::try_from(state.sync)?;tx.commit()?;super::reconcile::confirm_replay(db,required)?;
 let checked=preview_placement(db,authority,registry_revision,policy_revision,primary,policy,observations,trusted_apps)?;
 if checked.settings!=preview.settings||checked.plan!=preview.plan{return Err("Placement changed before ACK; reread authoritative state".into());}
 let active=db.query_one("SELECT withdrawn_at IS NULL FROM mb_managed_db_placement_intents WHERE intent_id=$1",&[&token])?;
 if !active.get::<_,bool>(0){return Err("Placement intent withdrawn before ACK".into());}Ok(checked)
}
/// Durable irreversible withdrawal, even for an old revision. Current
/// cluster admin + epoch required, no deletion or execution. A withdrawn
/// UUID never revives, including after clock changes or a retried request.
pub fn withdraw_intent(db:&mut Client,authority:Authority<'_>,intent:uuid::Uuid)->Res<()>{
 let mut tx=db.transaction()?;
 tx.batch_execute("SET LOCAL synchronous_commit='remote_apply'; SET LOCAL statement_timeout='30s'; SET LOCAL lock_timeout='10s'")?;
 let state=load(&mut tx,authority)?;require_sync(&mut tx,state.sync)?;
 let token=intent.to_string();
 let n=tx.execute("UPDATE mb_managed_db_placement_intents SET withdrawn_at=COALESCE(withdrawn_at,clock_timestamp()),withdrawn_by=COALESCE(withdrawn_by,$1) WHERE intent_id=$2 AND cluster_id=$3 AND epoch=$4",&[&authority.actor,&token,&authority.cluster,&authority.epoch])?;
 if n!=1{return Err("Exact current-epoch placement intent required".into());}
 let required=i32::try_from(state.sync)?;tx.commit()?;super::reconcile::confirm_replay(db,required)?;
 let _=view(db,authority)?;
 let row=db.query_one("SELECT withdrawn_at IS NOT NULL FROM mb_managed_db_placement_intents WHERE intent_id=$1 AND cluster_id=$2 AND epoch=$3",&[&token,&authority.cluster,&authority.epoch])?;
 if !row.get::<_,bool>(0){return Err("Withdrawal outcome requires authoritative reread".into());}Ok(())
}
/// Desired policy only, never starts/promotes/stops/deletes replicas.
/// Ambiguous commit response requires an authoritative reread.
pub fn change(db:&mut Client,authority:Authority<'_>,registry_revision:u64,expected_revision:u64,standby_count:usize)->Res<View>{
 let mut tx=db.transaction()?;
 tx.batch_execute("SET LOCAL synchronous_commit='remote_apply'; SET LOCAL statement_timeout='30s'; SET LOCAL lock_timeout='10s'")?;
 let mut state=load(&mut tx,authority)?;
 if !state.managed{return Err("External PostgreSQL is externally administered".into());}
 require_sync(&mut tx,state.sync)?;
 let next=state.policy.change(&state.registry,authority.actor,registry_revision,expected_revision,standby_count,state.sync)?;
 let previous=state.policy.total_copies;
 if next.revision!=state.policy.revision{
    let rev=i64::try_from(next.revision)?;let old=i64::try_from(expected_revision)?;
    let registry_rev=i64::try_from(registry_revision)?;let total=i32::try_from(next.total_copies)?;
    let changed=tx.execute("UPDATE mb_managed_db_policy SET policy_revision=$1,desired_total=$2 WHERE singleton AND policy_revision=$3 AND registry_revision=$4 AND epoch=$5",
       &[&rev,&total,&old,&registry_rev,&authority.epoch])?;
    if changed!=1{return Err("Copy policy compare-and-swap failed".into());}
    tx.execute("INSERT INTO mb_managed_db_policy_audit(policy_revision,registry_revision,epoch,actor,old_total,new_total) VALUES($1,$2,$3,$4,$5,$6)",
       &[&rev,&registry_rev,&authority.epoch,&authority.actor,&i32::try_from(previous)?,&total])?;
 }
 state.policy=next;let v=state.view();tx.commit()?;
 // Distinct synchronous application names; controller still must pin
 // actual peer identity and prevent privileged concurrent reconfiguration.
 let lsn:String=db.query_one("SELECT pg_current_wal_insert_lsn()::text",&[])?.get(0);
 for _ in 0..50{
    let row=db.query_one("SELECT pg_is_in_recovery(),current_setting('synchronous_standby_names'),
      (SELECT count(DISTINCT NULLIF(application_name,'')) FROM pg_stat_replication r JOIN pg_stat_ssl s USING(pid) WHERE r.state='streaming' AND s.ssl AND r.sync_state IN ('sync','quorum') AND replay_lsn >= $1::text::pg_lsn)",&[&lsn])?;
    if !row.get::<_,bool>(0)&&!row.get::<_,String>(1).trim().is_empty()&&usize::try_from(row.get::<_,i64>(2))?>=state.sync{
       // Do not acknowledge a stale or revoked policy after WAL confirmation.
       // An already committed change is not rolled back; caller must reread.
       let current=view(db,authority)?;
       if current!=v{return Err("Copy policy changed before replay acknowledgement; reread authoritative policy".into());}
       return Ok(current);
    }
    std::thread::sleep(std::time::Duration::from_millis(100));
 }
 Err("Copy policy commit outcome requires authoritative reread: replay unconfirmed".into())
}
#[cfg(all(test,unix))]
mod tests{
 use super::*;
 use multi_backup_core::cluster_access::{Server,Site};
 fn connect(socket:&str,port:u16)->Client{
    let mut db=Client::connect(&format!("host={socket} port={port} dbname=postgres sslmode=disable"),postgres::NoTls).unwrap();
    db.batch_execute("SET search_path TO mb_policy_fixture").unwrap();db
 }
 #[test]
 #[ignore="requires isolated PostgreSQL primary and two physical standbys"]
 fn physical_pg_copy_policy(){
    let socket=std::env::var("MB_OFFLINE_TEST_SOCKET").expect("isolated PG socket");
    let standby=std::env::var("MB_OFFLINE_TEST_STANDBY_SOCKET").expect("isolated PG standby");
    assert!(socket.starts_with("/tmp/")&&socket.ends_with("/primary-sock"));
    assert!(standby.starts_with("/tmp/")&&standby.ends_with("/standby-sock"));
    let mut db=Client::connect(&format!("host={socket} port=25432 dbname=postgres sslmode=disable"),postgres::NoTls).unwrap();
    db.batch_execute("CREATE SCHEMA mb_policy_fixture; SET search_path TO mb_policy_fixture; SET synchronous_commit=remote_apply").unwrap();
    db.batch_execute(SCHEMA).unwrap();
    let server=|n:&str|Server{id:n.into(),alias:n.into(),site:"rome".into(),administrators:["admin".into()].into()};
    let mut registry=Registry::bootstrap("c1","admin",server("n1"),Site{id:"rome".into(),alias:"rome".into(),administrators:["admin".into()].into()}).unwrap();
    registry.principals.insert("user".into());
    for n in ["n2","n3","n4","n5"]{registry=registry.join("admin",registry.revision,server(n),"rome","admin").unwrap();}
    let rr=registry.revision;
    db.execute("INSERT INTO mb_managed_db_policy VALUES(true,'c1',1,$1,$2,1,3,2,true)",
       &[&serde_json::to_value(&registry).unwrap(),&i64::try_from(rr).unwrap()]).unwrap();
    let authority=Authority{cluster:"c1",actor:"admin",epoch:1};
    assert_eq!(view(&mut db,authority).unwrap().desired_total,3);
    // Actual live synchronous application names are cross-checked against
    // a trusted fixture mapping; per-node replay/identity observations here
    // are synthetic. This does not qualify a distributed identity broker.
    use multi_backup_core::cluster_database_ha::Replica;
    let mut identity_tx=db.transaction().unwrap();
    let identity=primary_identity(&mut identity_tx).unwrap();identity_tx.commit().unwrap();
    let policy=Policy{expected:identity,durable_lsn:100,synchronous_standbys:2};
    let nodes=vec![
        PlacementNode{node:"n2".into(),eligible:true,existing_standby:true,replica:Some(Replica{node:"n2".into(),identity:policy.expected.clone(),replay_lsn:100,streaming:true,in_recovery:true,checksum_verified:true,snapshot_verified:true,writer_fenced:true})},
        PlacementNode{node:"n3".into(),eligible:true,existing_standby:true,replica:Some(Replica{node:"n3".into(),identity:policy.expected.clone(),replay_lsn:100,streaming:true,in_recovery:true,checksum_verified:true,snapshot_verified:true,writer_fenced:true})},
        PlacementNode{node:"n4".into(),eligible:true,existing_standby:false,replica:None},
        PlacementNode{node:"n5".into(),eligible:false,existing_standby:false,replica:None},
    ];
    let apps=BTreeMap::from([("n2".into(),"mb_standby".into()),("n3".into(),"mb_standby_two".into())]);
    let live=live_status(&mut db,authority,"n1",&apps).unwrap();
    assert_eq!(live.synchronous_healthy,2);assert_eq!(live.unmapped_connections,0);assert!(live.ready_for_policy);
    assert!(live.replicas.iter().all(|r|r.streaming&&r.tls&&r.replay_lsn.is_some()));
    let incomplete=BTreeMap::from([("n2".into(),"mb_standby".into())]);
    let partial=live_status(&mut db,authority,"n1",&incomplete).unwrap();
    assert_eq!(partial.unmapped_connections,1);assert!(!partial.ready_for_policy);
    let ambiguous=BTreeMap::from([("n2".into(),"mb_standby".into()),("n3".into(),"mb_standby".into())]);
    assert!(live_status(&mut db,authority,"n1",&ambiguous).is_err());
    assert!(live_status(&mut db,Authority{actor:"user",..authority},"n1",&apps).is_err());
    println!("PASS physical PostgreSQL live copy status, TLS replay/lag, missing mapping and unauthorized admin denial");
    let incomplete=preview_placement(&mut db,authority,rr,1,"n1",&policy,&nodes[..3],&apps).unwrap();
    assert_eq!(incomplete.plan.blocked,Some("membership_observation_incomplete"));
    assert!(incomplete.plan.seed_or_catch_up.is_empty()&&incomplete.plan.retirement_candidates.is_empty());
    assert!(record_intent(&mut db,authority,uuid::Uuid::new_v4(),rr,1,"n1",&policy,&nodes[..3],&apps).is_err());
    assert_eq!(db.query_one("SELECT count(*) FROM mb_managed_db_placement_intents",&[]).unwrap().get::<_,i64>(0),0);
    let preview=preview_placement(&mut db,authority,rr,1,"n1",&policy,&nodes,&apps).unwrap();
    assert_eq!(preview.plan.actual_ready_total,3);
    assert!(preview.plan.blocked.is_none()&&preview.plan.retirement_candidates.is_empty());
    assert!(preview_placement(&mut db,authority,rr,0,"n1",&policy,&nodes,&apps).is_err());
    assert!(preview_placement(&mut db,authority,rr-1,1,"n1",&policy,&nodes,&apps).is_err());
    assert!(preview_placement(&mut db,Authority{actor:"user",..authority},rr,1,"n1",&policy,&nodes,&apps).is_err());
    let mut foreign=policy.clone();foreign.expected.system_identifier=foreign.expected.system_identifier.wrapping_add(1);
    assert!(preview_placement(&mut db,authority,rr,1,"n1",&foreign,&nodes,&apps).is_err());
    let mut future=policy.clone();future.durable_lsn=u64::MAX;
    assert!(preview_placement(&mut db,authority,rr,1,"n1",&future,&nodes,&apps).is_err());
    let mut exaggerated=nodes.clone();exaggerated[0].replica.as_mut().unwrap().replay_lsn=u64::MAX;
    assert!(preview_placement(&mut db,authority,rr,1,"n1",&policy,&exaggerated,&apps).is_err());
    let mut bad=apps.clone();bad.insert("n3".into(),"mb_standby".into());
    assert!(preview_placement(&mut db,authority,rr,1,"n1",&policy,&nodes,&bad).is_err());
    bad.insert("n3".into(),"missing".into());
    assert!(preview_placement(&mut db,authority,rr,1,"n1",&policy,&nodes,&bad).is_err());
    assert!(change(&mut db,Authority{actor:"user",..authority},rr,1,3).is_err());
    assert!(change(&mut db,Authority{epoch:2,..authority},rr,1,3).is_err());
    assert!(change(&mut db,authority,rr-1,1,3).is_err());
    for n in [0,1,5,usize::MAX]{assert!(change(&mut db,authority,rr,1,n).is_err());}
    assert_eq!(change(&mut db,authority,rr,1,2).unwrap().policy_revision,1);
    assert_eq!(change(&mut db,authority,rr,1,3).unwrap().desired_total,4);
    let scaled=preview_placement(&mut db,authority,rr,2,"n1",&policy,&nodes,&apps).unwrap();
    assert_eq!(scaled.plan.seed_or_catch_up,vec!["n4".to_owned()]);
    let ticket=uuid::Uuid::new_v4();
    assert!(record_intent(&mut db,Authority{actor:"user",..authority},ticket,rr,2,"n1",&policy,&nodes,&apps).is_err());
    assert_eq!(record_intent(&mut db,authority,ticket,rr,2,"n1",&policy,&nodes,&apps).unwrap().plan,scaled.plan);
    assert_eq!(record_intent(&mut db,authority,ticket,rr,2,"n1",&policy,&nodes,&apps).unwrap().plan,scaled.plan);
    assert_eq!(db.query_one("SELECT count(*) FROM mb_managed_db_placement_intents",&[]).unwrap().get::<_,i64>(0),1);
    // Real Ed25519 signatures against current physical-PG peer enrollment.
    // These are advisory peer reviews, not consensus or writer fencing.
    use multi_backup_core::cluster_transport::{Channel,PeerEnvelope,sign_peer,peer_public_key};
    use sha2::{Digest,Sha256};
    db.batch_execute(super::super::peer::SCHEMA).unwrap();
    db.execute("INSERT INTO mb_peer_control VALUES(true,'c1',1,2)",&[]).unwrap();
    let cert_dir=std::path::Path::new(&socket).parent().unwrap();
    let peer_pin=hex::encode(Sha256::digest(std::fs::read(cert_dir.join("peer.der")).unwrap()));
    for (i,node) in ["n1","n2","n3","n4","n5"].iter().enumerate(){
       let seed=[(i+1) as u8;32];let public=peer_public_key(&seed).unwrap().to_vec();
       let pin=if *node=="n2"{peer_pin.clone()}else{format!("{:02x}",i+1).repeat(32)};
       db.execute("INSERT INTO mb_peer_enrolled VALUES($1,'boot',1,$2,$3,true)",&[node,&public,&pin]).unwrap();
    }
    // Real durable challenge rows with an independently generated Ed25519
    // fixture key (not evidence of an actual power device operation).
    db.batch_execute(fence_challenge::SCHEMA).unwrap();
    {
      use multi_backup_core::cluster_database_ha::fence_evidence::{FenceEvidence,FenceKind};
      use std::process::Command;
      let d=tempfile::tempdir_in(cert_dir).unwrap();
      let key=d.path().join("fencer.pem");let message=d.path().join("evidence");let sig=d.path().join("signature");
      assert!(Command::new("openssl").args(["genpkey","-algorithm","ED25519","-out"]).arg(&key).status().unwrap().success());
      let public=Command::new("openssl").args(["pkey","-in"]).arg(&key).args(["-pubout","-outform","DER"]).output().unwrap();
      assert!(public.status.success());let pk:[u8;32]=public.stdout[public.stdout.len()-32..].try_into().unwrap();
      let target=fence_challenge::Target{old_primary:"n1",old_boot:"boot",candidate:"n2",fencer:"fixture-pdu",external_key:&pk};
      let replica=nodes[0].replica.as_ref().unwrap();
      assert!(fence_challenge::issue(&mut db,Authority{actor:"user",..authority},&target,&policy).is_err());
      let ordinary=peer_public_key(&[1;32]).unwrap();
      assert!(fence_challenge::issue(&mut db,authority,&fence_challenge::Target{external_key:&ordinary,..target},&policy).is_err());
      assert!(fence_challenge::issue(&mut db,authority,&target,&policy).is_err());
      db.execute("INSERT INTO mb_db_external_fencers VALUES('c1','n1','fixture-pdu',$1,true)",&[&pk.to_vec()]).unwrap();
      assert!(fence_challenge::issue(&mut db,authority,&fence_challenge::Target{external_key:&[8;32],..target},&policy).is_err());
      let challenge=fence_challenge::issue(&mut db,authority,&target,&policy).unwrap();
      let clock:i64=db.query_one("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint",&[]).unwrap().get(0);
      let mut evidence=FenceEvidence{cluster:"c1".into(),epoch:1,old_primary:"n1".into(),old_boot:"boot".into(),candidate:"n2".into(),database:policy.expected.clone(),durable_lsn:policy.durable_lsn,challenge:challenge.clone(),fencer:"fixture-pdu".into(),kind:FenceKind::PowerOffLocked,issued_at:clock as u64,expires_at:clock as u64+45,signature:String::new()};
      std::fs::write(&message,evidence.signing_bytes().unwrap()).unwrap();
      assert!(Command::new("openssl").args(["pkeyutl","-sign","-inkey"]).arg(&key).args(["-rawin","-in"]).arg(&message).arg("-out").arg(&sig).status().unwrap().success());
      evidence.signature=hex::encode(std::fs::read(&sig).unwrap());
      let mut altered=evidence.clone();altered.kind=FenceKind::StorageWriteRevoked;
      assert!(fence_challenge::consume(&mut db,authority,&target,&policy,replica,&altered).is_err());
      assert!(fence_challenge::consume(&mut db,Authority{epoch:2,..authority},&target,&policy,replica,&evidence).is_err());
      db.execute("UPDATE mb_db_external_fencers SET enabled=false WHERE fencer='fixture-pdu'",&[]).unwrap();
      assert!(fence_challenge::consume(&mut db,authority,&target,&policy,replica,&evidence).is_err());
      db.execute("UPDATE mb_db_external_fencers SET enabled=true WHERE fencer='fixture-pdu'",&[]).unwrap();
      fence_challenge::consume(&mut db,authority,&target,&policy,replica,&evidence).unwrap();
      assert!(fence_challenge::consume(&mut db,authority,&target,&policy,replica,&evidence).is_err());
      let mut follower=connect(&standby,25433);
      assert_eq!(follower.query_one("SELECT count(*) FROM mb_db_fence_challenges WHERE challenge=$1 AND consumed_at IS NOT NULL",&[&challenge]).unwrap().get::<_,i64>(0),1);
      assert!(fence_challenge::issue(&mut follower,authority,&target,&policy).is_err());
      println!("PASS physical PostgreSQL independent fixture signature, single-use challenge replay, wrong key/epoch/tamper denial, synchronous standby consumption; no real fencing");
    }
    let initial=endorsement::review(&mut db,authority,ticket).unwrap();
    assert_eq!(initial.majority,3);assert!(!initial.majority_observed&&!initial.execution_authorized);
    let vote=endorsement::Vote{intent_id:ticket.to_string(),plan_sha256:initial.plan_sha256.clone()};
    let body=serde_json::to_vec(&vote).unwrap();
    let now:i64=db.query_one("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint",&[]).unwrap().get(0);
    for i in 2u8..=4{
       let pin=if i==2{peer_pin.clone()}else{format!("{i:02x}").repeat(32)};
       let mut e=PeerEnvelope{cluster:"c1".into(),sender:format!("n{i}"),recipient:"n1".into(),boot_id:"boot".into(),epoch:1,channel:Channel::Control,sequence:1,issued_at:now as u64,body_sha256:hex::encode(Sha256::digest(&body)),signature:String::new()};
       sign_peer(&mut e,&[i;32]).unwrap();
       assert!(endorsement::endorse(&mut db,"n1",&"ff".repeat(32),&e,&vote).is_err());
       let wrong=endorsement::Vote{intent_id:ticket.to_string(),plan_sha256:"0".repeat(64)};
       assert!(endorsement::endorse(&mut db,"n1",&pin,&e,&wrong).is_err());
       let reviewed=endorsement::endorse(&mut db,"n1",&pin,&e,&vote).unwrap();
       assert_eq!(reviewed.endorsers.len(),usize::from(i-1));assert!(!reviewed.execution_authorized);
       assert!(endorsement::endorse(&mut db,"n1",&pin,&e,&vote).is_err());
    }
    assert!(endorsement::review(&mut db,authority,ticket).unwrap().majority_observed);
    // Exercise the new advisory route with actual TLS handshake identity
    // and native sender, on one listener shared with ordinary health.
    {
      use multi_backup_core::cluster_transport::{Endpoint,Network,HeartbeatClient,SequenceStore,PlacementEndorsementRequest};
      use rustls::pki_types::{CertificateDer,PrivateKeyDer};
      use std::{sync::Arc,time::Duration,process::Command};
      let cert=|name:&str|CertificateDer::from(std::fs::read(cert_dir.join(format!("{name}.der"))).unwrap());
      let private=|name:&str|PrivateKeyDer::try_from(std::fs::read(cert_dir.join(format!("{name}-key.der"))).unwrap()).unwrap();
      let sock=socket.clone();
      let app=axum::Router::new().route("/healthz",axum::routing::get(||async{"ok"}))
         .merge(super::super::https::control_routes(Arc::new(move|actual,req|endorsement::endorse(&mut connect(&sock,25432),"n1",actual,&req.envelope,&req.vote))));
      let acceptor=super::super::https::PeerAcceptor::new(vec![cert("ca")],vec![cert("server")],private("server")).unwrap();
      let listener=std::net::TcpListener::bind("127.0.0.1:0").unwrap();listener.set_nonblocking(true).unwrap();let addr=listener.local_addr().unwrap();
      let rt=tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
      let server=rt.block_on(async{let server=axum_server::from_tcp(listener).unwrap().acceptor(acceptor);tokio::spawn(async move{server.serve(app.into_make_service()).await.unwrap();})});
      let endpoint=Endpoint{origin:format!("https://localhost:{}",addr.port()),network:Network::Wan,allow_wan:true};
      let client=|name:&str|HeartbeatClient::new(&endpoint,"n1",vec![cert("ca")],vec![cert(name)],private(name)).unwrap();
      let t=tempfile::tempdir_in(cert_dir).unwrap();let root=t.path().canonicalize().unwrap();
      let mut counter=SequenceStore::init(&root,"c1","n2",1,[8;32]).unwrap();
      let clock:i64=db.query_one("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint",&[]).unwrap().get(0);
      assert!(client("peer").endorse_placement(&mut counter,"boot",clock as u64,&[2;32],&vote).is_err()); // replay seq 1
      assert!(client("other").endorse_placement(&mut counter,"boot",clock as u64,&[2;32],&vote).is_err()); // wrong TLS leaf seq 2
      let accepted=client("peer").endorse_placement(&mut counter,"boot",clock as u64,&[2;32],&vote).unwrap();
      assert!(accepted.majority_observed&&!accepted.execution_authorized);assert_eq!(counter.last().unwrap(),3);
      drop(counter);let mut counter=SequenceStore::open(&root,"c1","n2",1,[8;32]).unwrap();
      let accepted=client("peer").endorse_placement(&mut counter,"boot",clock as u64,&[2;32],&vote).unwrap();
      assert!(accepted.majority_observed&&!accepted.execution_authorized);assert_eq!(counter.last().unwrap(),4);
      let mut e=PeerEnvelope{cluster:"c1".into(),sender:"n2".into(),recipient:"n1".into(),boot_id:"boot".into(),epoch:1,channel:Channel::Control,sequence:5,issued_at:clock as u64,body_sha256:hex::encode(Sha256::digest(&body)),signature:String::new()};
      sign_peer(&mut e,&[2;32]).unwrap();
      let wire=serde_json::to_string(&PlacementEndorsementRequest{envelope:e,vote:vote.clone()}).unwrap();
      let curl=|path:&str,payload:Option<&str>|{
         let mut cmd=Command::new("curl");
         cmd.args(["--noproxy","*","--silent","--show-error","--max-time","15","--output","/dev/null","--write-out","%{http_code}","--cacert"]).arg(cert_dir.join("ca.pem"));
         if let Some(b)=payload{cmd.arg("-H").arg(format!("X-Forwarded-Client-Cert: {peer_pin}")).args(["-H","Content-Type: application/json","--data-binary",b]);}
         let output=cmd.arg(format!("https://localhost:{}{path}",addr.port())).output().unwrap();assert!(output.status.success());String::from_utf8(output.stdout).unwrap()
      };
      assert_eq!(curl("/healthz",None),"200");
      assert_eq!(curl("/api/cluster/v1/control",Some(&wire)),"403");
      assert_eq!(curl("/api/cluster/v1/control",Some(&"x".repeat(4097))),"413");
      assert_eq!(db.query_one("SELECT sequence FROM mb_managed_db_endorsement_cursor WHERE sender='n2'",&[]).unwrap().get::<_,i64>(0),4);
      server.abort();rt.block_on(async{let _=server.await;});
      println!("PASS physical HTTPS advisory control, durable native sender restart, spoof and replay denial, no execution authority");
    }
    db.execute("UPDATE mb_peer_enrolled SET admitted=false WHERE node='n3'",&[]).unwrap();
    assert!(!endorsement::review(&mut db,authority,ticket).unwrap().majority_observed);
    db.execute("UPDATE mb_peer_enrolled SET admitted=true,boot_id='restarted' WHERE node='n3'",&[]).unwrap();
    assert!(!endorsement::review(&mut db,authority,ticket).unwrap().majority_observed);
    assert!(withdraw_intent(&mut db,Authority{actor:"user",..authority},ticket).is_err());
    assert!(withdraw_intent(&mut db,Authority{epoch:2,..authority},ticket).is_err());
    withdraw_intent(&mut db,authority,ticket).unwrap();withdraw_intent(&mut db,authority,ticket).unwrap();
    assert!(endorsement::review(&mut db,authority,ticket).is_err());
    println!("PASS physical signed placement endorsements, distinct majority, exact intent digest, replay/revocation/restart/withdrawal denial; no execution authority");
    assert!(record_intent(&mut db,authority,ticket,rr,2,"n1",&policy,&nodes,&apps).is_err());
    assert_eq!(db.query_one("SELECT count(*) FROM mb_managed_db_placement_intents WHERE withdrawn_at IS NOT NULL AND withdrawn_by='admin'",&[]).unwrap().get::<_,i64>(0),1);
    assert!(record_intent(&mut db,authority,ticket,rr,1,"n1",&policy,&nodes,&apps).is_err());
    assert!(scaled.plan.retirement_candidates.is_empty());
    assert!(preview_placement(&mut db,authority,rr,1,"n1",&policy,&nodes,&apps).is_err());
    let barrier=std::sync::Arc::new(std::sync::Barrier::new(2));
    let outcomes=std::thread::scope(|s|{
       let mut workers=Vec::new();
       for _ in 0..2{
          let b=barrier.clone();let sock=&socket;
          workers.push(s.spawn(move||{let mut conn=connect(sock,25432);b.wait();change(&mut conn,authority,rr,2,4).is_ok()}));
       }
       workers.into_iter().map(|w|w.join().unwrap()).collect::<Vec<_>>()
    });
    assert_eq!(outcomes.iter().filter(|x|**x).count(),1);
    assert_eq!(view(&mut db,authority).unwrap().desired_total,5);
    assert!(record_intent(&mut db,authority,ticket,rr,3,"n1",&policy,&nodes,&apps).is_err());
    assert_eq!(change(&mut db,authority,rr,3,2).unwrap().desired_total,3);
    db.execute("UPDATE mb_managed_db_policy SET managed=false WHERE singleton",&[]).unwrap();
    assert!(!view(&mut db,authority).unwrap().managed);
    assert!(change(&mut db,authority,rr,4,3).is_err());
    db.execute("UPDATE mb_managed_db_policy SET managed=true WHERE singleton",&[]).unwrap();
    assert_eq!(db.query_one("SELECT count(*) FROM mb_managed_db_policy_audit",&[]).unwrap().get::<_,i64>(0),3);
    let mut replica=connect(&standby,25433);
    assert!(change(&mut replica,authority,rr,4,3).is_err());
    assert!(preview_placement(&mut replica,authority,rr,4,"n1",&policy,&nodes,&apps).is_err());
    println!("PASS revision-bound PostgreSQL placement preview, real synchronous application mapping, stale/unauthorized/ambiguous denial and no side effects");
    println!("PASS durable managed copy policy admin/epoch/CAS, concurrent writers, scale bounds, external mode, audit and standby write rejection");
 }
}
