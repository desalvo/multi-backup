//! Decisions for one authoritative PostgreSQL physical replication group.
//! Never promote from this model alone: observations require authenticated
//! DB status, a consensus-backed controller, and independent writer fencing.
use serde::{Deserialize,Serialize};
use std::collections::BTreeSet;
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
        let mut nodes=BTreeSet::new();
        for r in replicas{
            if r.node.is_empty()||!nodes.insert(&r.node){return Err("Invalid/duplicate replica identity".into());}
        }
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
}
