//! Decisions for one authoritative PostgreSQL physical replication group.
//! Never promote from this model alone: observations require authenticated
//! DB status, a consensus-backed controller, and independent writer fencing.
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet};
use crate::cluster_access::{Registry,ControlAction};
type Res<T>=Result<T,String>;
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub struct Identity{pub system_identifier:u64,pub major:u16,pub timeline:u32}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replica{
    pub node:String,pub identity:Identity,pub replay_lsn:u64,
    pub streaming:bool,pub in_recovery:bool,pub checksum_verified:bool,
    pub snapshot_verified:bool,pub writer_fenced:bool,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy{
    pub expected:Identity,
    /// Last durable acknowledged commit fence from the trusted control plane.
    pub durable_lsn:u64,
    pub synchronous_standbys:usize,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize)]
#[serde(rename_all="snake_case")]
pub enum JoinState{SeedRequired,CatchUp,ReadyLearner,WrongIdentity,UnsafeWriter}
impl Policy{
    fn validate(&self)->Res<()>{
        if self.expected.system_identifier==0||self.expected.major<16||self.expected.timeline==0||
           self.synchronous_standbys==0||self.synchronous_standbys>16{return Err("Invalid PostgreSQL HA policy".into());}Ok(())
    }
    pub fn join_state(&self,r:&Replica)->Res<JoinState>{
        self.validate()?;
        if !r.in_recovery||!r.writer_fenced{return Ok(JoinState::UnsafeWriter);}
        if r.identity!=self.expected{return Ok(JoinState::WrongIdentity);}
        if !r.snapshot_verified||!r.checksum_verified{return Ok(JoinState::SeedRequired);}
        if !r.streaming||r.replay_lsn<self.durable_lsn{return Ok(JoinState::CatchUp);}
        Ok(JoinState::ReadyLearner)
    }
    /// Select only an authenticated, fenced standby which has replayed all
    /// acknowledged commits. Caller must independently fence the old primary,
    /// hold quorum/term lease, and verify ancestry after actual promotion.
    pub fn promotion_candidate(&self,replicas:&[Replica],old_primary_fenced:bool,quorum:bool)->Res<Option<String>>{
        self.validate()?;
        if !old_primary_fenced||!quorum{return Ok(None);}
        if replicas.len()>4096{return Err("Too many authenticated replica observations".into());}
        let mut nodes=BTreeSet::new();
        for r in replicas{
            if r.node.is_empty()||r.node.len()>128||r.node.chars().any(char::is_control)||!nodes.insert(&r.node){return Err("Invalid/duplicate replica identity".into());}
        }
        // A second possibly writable standby must block the whole election,
        // not merely be filtered out as an ineligible candidate.
        if replicas.iter().any(|r|!r.in_recovery||!r.writer_fenced){return Ok(None);}
        Ok(replicas.iter().filter(|r|self.join_state(r).ok()==Some(JoinState::ReadyLearner))
           .max_by(|a,b|a.replay_lsn.cmp(&b.replay_lsn).then_with(||b.node.cmp(&a.node))).map(|r|r.node.clone()))
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn policy()->Policy{Policy{expected:Identity{system_identifier:42,major:16,timeline:1},durable_lsn:100,synchronous_standbys:1}}
    fn replica(n:&str,lsn:u64)->Replica{Replica{node:n.into(),identity:policy().expected,replay_lsn:lsn,streaming:true,in_recovery:true,checksum_verified:true,snapshot_verified:true,writer_fenced:true}}
    #[test]fn join_requires_verified_seed_and_replay(){
        let p=policy();let mut r=replica("b",99);assert_eq!(p.join_state(&r).unwrap(),JoinState::CatchUp);
        r.replay_lsn=100;assert_eq!(p.join_state(&r).unwrap(),JoinState::ReadyLearner);
        r.snapshot_verified=false;assert_eq!(p.join_state(&r).unwrap(),JoinState::SeedRequired);
        r.identity.system_identifier=43;assert_eq!(p.join_state(&r).unwrap(),JoinState::WrongIdentity);
        r.in_recovery=false;assert_eq!(p.join_state(&r).unwrap(),JoinState::UnsafeWriter);
    }
    #[test]fn no_stale_or_unfenced_promotion(){
        let p=policy();let mut c=replica("c",120);c.identity.timeline=2;
        let r=vec![replica("a",99),replica("b",100),c];
        assert_eq!(p.promotion_candidate(&r,false,true).unwrap(),None);
        assert_eq!(p.promotion_candidate(&r,true,false).unwrap(),None);
        assert_eq!(p.promotion_candidate(&r,true,true).unwrap(),Some("b".into()));
        assert_eq!(p.promotion_candidate(&r[..1],true,true).unwrap(),None);
    }
    #[test]fn unsafe_nonwinning_replica_blocks_promotion(){
        let p=policy();let good=replica("good",110);let mut unsafe_replica=replica("unsafe",80);
        unsafe_replica.writer_fenced=false;
        assert_eq!(p.promotion_candidate(&[good.clone(),unsafe_replica.clone()],true,true).unwrap(),None);
        unsafe_replica.writer_fenced=true;unsafe_replica.in_recovery=false;
        assert_eq!(p.promotion_candidate(&[good,unsafe_replica],true,true).unwrap(),None);
        let invalid=replica("bad\nname",120);
        assert!(p.promotion_candidate(&[invalid],true,true).is_err());
    }
}

/// Desired total includes the primary. It is not the synchronous ACK count.
/// Stored once in the authoritative cluster DB; never a per-node setting.
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub struct CopyPolicy{pub revision:u64,pub total_copies:usize}
impl Default for CopyPolicy{
    fn default()->Self{Self{revision:1,total_copies:3}}
}
impl CopyPolicy{
    /// Proposal only; authenticate actor, read membership/grants and CAS
    /// both revisions within a fenced authoritative DB transaction.
    pub fn change(&self,registry:&Registry,actor:&str,registry_revision:u64,
        expected_revision:u64,standby_count:usize,synchronous_standbys:usize)->Res<Self>{
        registry.validate()?;
        if !registry.control(actor,ControlAction::ManageCluster,None)||
            registry_revision!=registry.revision||expected_revision!=self.revision||self.revision==0{
            return Err("Cluster administrator and current policy/membership revisions required".into());
        }
        let total=standby_count.checked_add(1).ok_or("Replica count overflow")?;
        if total<3||total>registry.servers.len()||synchronous_standbys==0||
            synchronous_standbys>standby_count||synchronous_standbys>16{
            return Err("Require one primary and at least two standbys, at most one copy per enrolled server, without weakening synchronous policy".into());
        }
        if total==self.total_copies{return Ok(self.clone());}
        Ok(Self{revision:self.revision.checked_add(1).ok_or("Copy policy revision overflow")?,total_copies:total})
    }
}
/// Values are obtained from trusted controller observations, never a UI
/// request. Eligible nodes have compatible DB format, verified identity,
/// sufficient capacity and current admission. A standby's durable replay
/// state is independently checked with Policy::join_state.
#[derive(Clone,Debug)]
pub struct PlacementNode{
    pub node:String,pub eligible:bool,pub existing_standby:bool,
    pub replica:Option<Replica>,
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize)]
pub struct PlacementPlan{
    pub desired_total:usize,pub actual_ready_total:usize,
    pub target_nodes:BTreeSet<String>,pub seed_or_catch_up:Vec<String>,
    /// Retire suggestions only: never direct deletion or fencing authority.
    pub retirement_candidates:Vec<String>,pub blocked:Option<&'static str>,
}
/// Prefer distinct sites, preserve healthy replicas where possible and
/// avoid needless reseeding. Primary remains fixed. No retirement until the
/// complete desired target is caught up and the current synchronous
/// acknowledgement set is proven to remain available after retirement.
pub fn plan_copies(config:&CopyPolicy,registry:&Registry,db:&Policy,primary:&str,
    observations:&[PlacementNode],sync_nodes:&BTreeSet<String>)->Res<PlacementPlan>{
    registry.validate()?;db.validate()?;
    if config.revision==0||config.total_copies<3||config.total_copies-1<db.synchronous_standbys||
       !registry.servers.contains_key(primary){return Err("Invalid copy policy or primary".into());}
    if observations.len()>4096||sync_nodes.len()>4096{return Err("Too many placement observations".into());}
    let mut by_node=BTreeMap::new();let mut ready=BTreeSet::new();let mut unsafe_observation=false;let mut unverified_existing=false;
    for n in observations{
        if n.node==primary||!registry.servers.contains_key(&n.node)||
           by_node.insert(n.node.clone(),n).is_some()||
           n.replica.as_ref().is_some_and(|r|r.node!=n.node||!n.existing_standby){
            return Err("Invalid or duplicate placement observation".into());
        }
        if n.existing_standby{
            match n.replica.as_ref(){
                None=>unverified_existing=true,
                Some(r)=>match db.join_state(r)?{
                    JoinState::UnsafeWriter|JoinState::WrongIdentity=>unsafe_observation=true,
                    JoinState::ReadyLearner if n.eligible=>{ready.insert(n.node.clone());},
                    _=>{}
                }
            }
        }
    }
    let mut plan=PlacementPlan{desired_total:config.total_copies,actual_ready_total:1+ready.len(),
        target_nodes:[primary.to_owned()].into(),seed_or_catch_up:vec![],retirement_candidates:vec![],blocked:None};
    // Never propose reseeding or retirement of a possibly live writer, a
    // foreign database identity, or an existing unobserved standby.
    if unsafe_observation{plan.blocked=Some("unsafe_or_foreign_replica");return Ok(plan);}
    if unverified_existing{plan.blocked=Some("existing_replica_unverified");return Ok(plan);}
    if sync_nodes.iter().any(|n|!by_node.get(n).is_some_and(|o|o.existing_standby)){
        return Err("Synchronous node not an observed standby".into());
    }
    // A missing enrolled member cannot be assumed absent or fenced. No
    // seed, catch-up or retirement actions on an incomplete membership view.
    if by_node.len()+1!=registry.servers.len(){plan.blocked=Some("membership_observation_incomplete");return Ok(plan);}
    if config.total_copies>registry.servers.len(){
        plan.blocked=Some("desired_exceeds_membership");return Ok(plan);
    }
    let mut sites:BTreeSet<String>=[registry.servers[primary].site.clone()].into();
    while plan.target_nodes.len()<config.total_copies{
        let best=by_node.values().filter(|n|n.eligible&&!plan.target_nodes.contains(&n.node))
            .min_by_key(|n|(sites.contains(&registry.servers[&n.node].site),!ready.contains(&n.node),
                !n.existing_standby,n.node.clone()));
        let Some(n)=best else{
            // Never leak a partially constructed action list in a blocked plan.
            plan.target_nodes=[primary.to_owned()].into();
            plan.seed_or_catch_up.clear();plan.retirement_candidates.clear();
            plan.blocked=Some("insufficient_eligible_nodes");return Ok(plan);
        };
        plan.target_nodes.insert(n.node.clone());sites.insert(registry.servers[&n.node].site.clone());
        if !ready.contains(&n.node){plan.seed_or_catch_up.push(n.node.clone());}
    }
    if !plan.seed_or_catch_up.is_empty(){return Ok(plan);}
    if sync_nodes.iter().filter(|n|ready.contains(*n)&&plan.target_nodes.contains(*n)).count()<db.synchronous_standbys{
        // A blocked reconciliation must never expose an actionable target
        // set, even when the only missing proof is synchronous protection.
        plan.target_nodes=[primary.to_owned()].into();
        plan.seed_or_catch_up.clear();plan.retirement_candidates.clear();
        plan.blocked=Some("synchronous_protection_not_verified");return Ok(plan);
    }
    plan.retirement_candidates=by_node.values().filter(|n|n.existing_standby&&!plan.target_nodes.contains(&n.node))
        .map(|n|n.node.clone()).collect();
    Ok(plan)
}
#[cfg(test)]
mod copy_tests{
    use super::*;
    use crate::cluster_access::{Server,Site};
    fn registry()->Registry{
        let mut r=Registry::bootstrap("cluster","admin",Server{id:"n1".into(),alias:"n1".into(),site:"rome".into(),administrators:["admin".into()].into()},
            Site{id:"rome".into(),alias:"rome".into(),administrators:["admin".into()].into()}).unwrap();
        r.principals.insert("local".into());
        for site in ["paris","berlin"]{r.sites.insert(site.into(),Site{id:site.into(),alias:site.into(),administrators:["local".into()].into()});}
        for (n,site) in [("n2","rome"),("n3","paris"),("n4","berlin"),("n5","rome")]{
            r.servers.insert(n.into(),Server{id:n.into(),alias:n.into(),site:site.into(),administrators:["local".into()].into()});
        }
        r.validate().unwrap();r
    }
    fn db()->Policy{Policy{expected:Identity{system_identifier:42,major:16,timeline:1},durable_lsn:100,synchronous_standbys:1}}
    fn node(n:&str,existing:bool,lsn:u64)->PlacementNode{
        PlacementNode{node:n.into(),eligible:true,existing_standby:existing,replica:if existing{
            Some(Replica{node:n.into(),identity:db().expected,replay_lsn:lsn,streaming:true,in_recovery:true,
                checksum_verified:true,snapshot_verified:true,writer_fenced:true})}else{None}}
    }
    #[test]fn admin_only_bounds_and_cas(){
        let r=registry();let p=CopyPolicy::default();
        for count in [0,1,5,usize::MAX]{assert!(p.change(&r,"admin",r.revision,1,count,1).is_err());}
        assert!(p.change(&r,"local",r.revision,1,4,1).is_err());
        assert!(p.change(&r,"admin",r.revision,0,4,1).is_err());
        assert!(p.change(&r,"admin",0,1,4,1).is_err());
        assert!(p.change(&r,"admin",r.revision,1,2,3).is_err());
        let next=p.change(&r,"admin",r.revision,1,4,1).unwrap();
        assert_eq!(next.total_copies,5);assert_eq!(next.revision,2);
        assert_eq!(next.change(&r,"admin",r.revision,2,2,1).unwrap().total_copies,3);
    }
    #[test]fn foreign_unfenced_and_unknown_existing_replica_block_all_actions(){
        let r=registry();let p=CopyPolicy::default();let db=db();
        let base=vec![node("n2",true,100),node("n3",true,100),node("n4",true,100)];
        let sync=["n3".into()].into();
        for case in 0..4{
            let mut observed=base.clone();
            match case{
                0=>observed[2].replica.as_mut().unwrap().writer_fenced=false,
                1=>observed[2].replica.as_mut().unwrap().identity.system_identifier=999,
                2=>observed[2].replica.as_mut().unwrap().in_recovery=false,
                _=>observed[2].replica=None,
            }
            observed[2].eligible=false;
            let plan=plan_copies(&p,&r,&db,"n1",&observed,&sync).unwrap();
            assert_eq!(plan.blocked,Some(if case==3{"existing_replica_unverified"}else{"unsafe_or_foreign_replica"}));
            assert!(plan.seed_or_catch_up.is_empty()&&plan.retirement_candidates.is_empty());
        }
        assert!(plan_copies(&p,&r,&db,"n1",&base,&["unknown".into()].into()).is_err());
    }
    #[test]fn missing_member_blocks_reconciliation(){
        let r=registry();let p=CopyPolicy::default();let db=db();
        let observed=vec![node("n2",true,100),node("n3",true,100),node("n4",true,100)];
        let plan=plan_copies(&p,&r,&db,"n1",&observed,&["n3".into()].into()).unwrap();
        assert_eq!(plan.blocked,Some("membership_observation_incomplete"));
        assert!(plan.seed_or_catch_up.is_empty()&&plan.retirement_candidates.is_empty());
    }
    #[test]fn incomplete_placement_never_returns_partial_seed_actions(){
        let r=registry();let p=CopyPolicy{revision:1,total_copies:4};let db=db();
        let mut nodes=vec![node("n2",true,100),node("n3",false,0),node("n4",false,0),node("n5",false,0)];
        nodes[2].eligible=false;nodes[3].eligible=false;
        let result=plan_copies(&p,&r,&db,"n1",&nodes,&["n2".into()].into()).unwrap();
        assert_eq!(result.blocked,Some("insufficient_eligible_nodes"));
        assert_eq!(result.target_nodes,BTreeSet::from(["n1".to_owned()]));
        assert!(result.seed_or_catch_up.is_empty()&&result.retirement_candidates.is_empty());
    }
    #[test]fn scale_up_and_down_without_unsafe_retirement(){
        let r=registry();let p=CopyPolicy::default();let db=db();
        let nodes=vec![node("n2",true,100),node("n3",true,100),node("n4",false,0),node("n5",false,0)];
        let sync=["n3".into()].into();
        let bigger=p.change(&r,"admin",r.revision,1,4,1).unwrap();
        let plan=plan_copies(&bigger,&r,&db,"n1",&nodes,&sync).unwrap();
        assert_eq!(plan.seed_or_catch_up.len(),2);assert!(plan.retirement_candidates.is_empty());
        // A better site must be seeded before retiring the colocated copy.
        let plan=plan_copies(&p,&r,&db,"n1",&nodes,&sync).unwrap();
        assert_eq!(plan.seed_or_catch_up,vec!["n4".to_owned()]);assert!(plan.retirement_candidates.is_empty());
        let mut nodes=nodes;nodes[2]=node("n4",true,100);
        let plan=plan_copies(&p,&r,&db,"n1",&nodes,&sync).unwrap();
        assert_eq!(plan.retirement_candidates,vec!["n2".to_owned()]);
        let unsafe_sync=["n2".into()].into();
        let blocked=plan_copies(&p,&r,&db,"n1",&nodes,&unsafe_sync).unwrap();
        assert_eq!(blocked.blocked,Some("synchronous_protection_not_verified"));
        assert_eq!(blocked.target_nodes,BTreeSet::from(["n1".to_owned()]));
        assert!(blocked.seed_or_catch_up.is_empty()&&blocked.retirement_candidates.is_empty());
        nodes[2].eligible=false;nodes[3].eligible=false;nodes[1].eligible=false;
        let blocked=plan_copies(&p,&r,&db,"n1",&nodes,&sync).unwrap();
        assert_eq!(blocked.blocked,Some("insufficient_eligible_nodes"));assert!(blocked.retirement_candidates.is_empty());
    }
}

#[path="cluster_db_fence_evidence.rs"]
pub mod fence_evidence;
