//! Pure, fail-closed cluster control policy. Inputs MUST originate from the
//! authenticated membership registry and trusted DB clock. Decisions are
//! proposals, not distributed leases or proof of consensus. Commit with a
//! fenced serializable transaction before allowing distributed side effects.
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet};
type Res<T>=Result<T,String>;
pub type Generation=u64;
fn id(s:&str)->bool{!s.is_empty()&&s.len()<=128&&s!="."&&s!=".."&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
fn version(s:&str)->bool{let v:Vec<_>=s.split('.').collect();v.len()==3&&v.iter().all(|p|!p.is_empty()&&p.len()<=9&&(p.len()==1||!p.starts_with('0'))&&p.bytes().all(|b|b.is_ascii_digit()))}
fn digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy{
    pub minimum_voters:usize,
    pub heartbeat_ttl_secs:u64,
    pub upgrade_stable_secs:u64,
    pub repair_grace_secs:u64,
    pub rebalance_stable_secs:u64,
    pub max_repair_jobs:u16,
    pub max_repair_bytes_per_sec:u64,
    /// Operator-approved exact release -> monotonically ordered compatibility
    /// generation. SemVer by itself is NOT proof of interoperability.
    pub releases:BTreeMap<String,Generation>,
}
impl Policy{
    pub fn validate(&self)->Res<()>{
        if !(3..=128).contains(&self.minimum_voters)||!(15..=600).contains(&self.heartbeat_ttl_secs)||
            !(5..=3600).contains(&self.upgrade_stable_secs)||self.repair_grace_secs<self.heartbeat_ttl_secs||
            self.repair_grace_secs>86400||self.rebalance_stable_secs<self.repair_grace_secs||
            self.rebalance_stable_secs>604800||!(1..=64).contains(&self.max_repair_jobs)||
            self.max_repair_bytes_per_sec==0||self.releases.is_empty()||self.releases.len()>256||
            self.releases.iter().any(|(v,g)|!version(v)||*g==0){
            return Err("Invalid cluster control policy".into());
        } Ok(())
    }
    pub fn quorum(&self,voters:usize)->usize{self.minimum_voters.max(voters/2+1)}
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub struct Membership{pub epoch:u64,pub active_generation:Generation,pub voters:BTreeSet<String>}
impl Membership{
    fn validate(&self,p:&Policy)->Res<()>{
        if self.epoch==0||self.active_generation==0||self.voters.len()<p.minimum_voters||self.voters.len()>128||
            self.voters.iter().any(|v|!id(v))||!p.releases.values().any(|g|*g==self.active_generation){
            return Err("Invalid committed membership".into());
        }Ok(())
    }
}
/// The registry authenticates identity and current boot incarnation and resets
/// compatible_since whenever release, process, or continuous health changes.
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation{
    pub node:String,pub release:String,pub boot_id:String,
    pub last_seen:u64,pub compatible_since:u64,
    pub draining:bool,
    /// True only after independently verified writer fencing for any prior
    /// process incarnation. Never infer it from heartbeat expiry alone.
    pub previous_writer_fenced:bool,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum NodeState{Active,NoQuorum,UpgradeWaiting,UpgradeRequired,UnknownRelease,Unavailable,Draining,Unfenced,NotMember}
#[derive(Clone,Debug,Serialize,PartialEq,Eq)]
pub struct Decision{
    pub expected_epoch:u64,pub current_generation:Generation,
    pub proposed_generation:Option<Generation>,pub quorum:usize,
    pub eligible_voters:BTreeSet<String>,pub nodes:BTreeMap<String,NodeState>,
}
fn fresh(o:&Observation,p:&Policy,now:u64)->bool{
    o.compatible_since<=o.last_seen&&o.last_seen<=now&&now-o.last_seen<=p.heartbeat_ttl_secs
}
pub fn decide(p:&Policy,m:&Membership,observations:&[Observation],now:u64)->Res<Decision>{
    p.validate()?;m.validate(p)?;
    if observations.len()>4096{return Err("Too many observations".into());}
    let mut by_node=BTreeMap::new();let mut cohorts:BTreeMap<Generation,BTreeSet<String>>=BTreeMap::new();
    let mut windows:BTreeMap<Generation,Vec<(u64,u64)>>=BTreeMap::new();
    for o in observations{
        if !id(&o.node)||!id(&o.boot_id)||!version(&o.release)||o.last_seen>now||o.compatible_since>o.last_seen||
            by_node.insert(o.node.as_str(),o).is_some(){return Err("Invalid or duplicate authenticated observation".into());}
        if !m.voters.contains(&o.node)||!fresh(o,p,now)||o.draining||!o.previous_writer_fenced{continue;}
        if let Some(g)=p.releases.get(&o.release).copied().filter(|g|*g>=m.active_generation){
            cohorts.entry(g).or_default().insert(o.node.clone());
            windows.entry(g).or_default().push((o.compatible_since,o.last_seen));
        }
    }
    let quorum=p.quorum(m.voters.len());
    // A silent peer cannot accrue stability. Require one common interval
    // supported by a quorum of actual observations. Its left endpoint can
    // always be chosen at a member's compatible_since (at most 128 voters).
    let proposed_generation=windows.iter().rev().find_map(|(&generation, intervals)| {
        if generation<=m.active_generation || intervals.len()<quorum {return None;}
        intervals.iter().any(|&(start,_)| {
            let Some(end)=start.checked_add(p.upgrade_stable_secs) else {return false;};
            intervals.iter().filter(|&&(since,seen)|since<=start && seen>=end)
                .take(quorum).count()==quorum
        }).then_some(generation)
    });
    // A proposed upgrade MUST NOT admit new generation work before commit.
    let current=cohorts.remove(&m.active_generation).unwrap_or_default();
    let eligible_voters=if proposed_generation.is_none()&&current.len()>=quorum{current}else{BTreeSet::new()};
    let mut nodes=BTreeMap::new();
    for n in m.voters.iter().map(String::as_str).chain(by_node.keys().copied()){
        let state=if !m.voters.contains(n){NodeState::NotMember}
        else if let Some(o)=by_node.get(n){
            if !fresh(o,p,now){NodeState::Unavailable}
            else if o.draining{NodeState::Draining}
            else if !o.previous_writer_fenced{NodeState::Unfenced}
            else{match p.releases.get(&o.release){
                None=>NodeState::UnknownRelease,
                Some(g) if *g<m.active_generation=>NodeState::UpgradeRequired,
                Some(g) if *g>m.active_generation=>NodeState::UpgradeWaiting,
                Some(_) if eligible_voters.contains(n)=>NodeState::Active,
                Some(_)=>NodeState::NoQuorum,
            }}
        }else{NodeState::Unavailable};
        nodes.insert(n.to_string(),state);
    }
    Ok(Decision{expected_epoch:m.epoch,current_generation:m.active_generation,proposed_generation,quorum,eligible_voters,nodes})
}
/// Only a fenced controller can use this proposal. Re-evaluate the exact
/// authenticated registry under the same lock as the durable epoch CAS.
/// All prior-generation writers must be fenced before commit; a boolean is
/// NOT evidence by itself, the caller must verify actual fencing receipts.
pub fn next_generation(p:&Policy,m:&Membership,obs:&[Observation],now:u64,all_old_writers_fenced:bool)->Res<Option<Membership>>{
    let d=decide(p,m,obs,now)?;
    let Some(g)=d.proposed_generation else{return Ok(None);};
    if !all_old_writers_fenced{return Err("Prior-generation writer fencing required".into());}
    Ok(Some(Membership{epoch:m.epoch.checked_add(1).ok_or("Epoch overflow")?,active_generation:g,voters:m.voters.clone()}))
}
/// Joint membership transition: authenticated votes cover both old and new
/// sets at the same epoch. Joining observers have no voting rights until
/// approved; detach requires drain, writer fence and storage safety proof.
pub fn membership_change(p:&Policy,m:&Membership,new_voters:BTreeSet<String>,votes:&BTreeSet<String>,
                         expected_epoch:u64,removed_drained_and_storage_safe:&BTreeSet<String>)->Res<Membership>{
    p.validate()?;m.validate(p)?;
    if expected_epoch!=m.epoch||new_voters==m.voters||new_voters.len()<p.minimum_voters||new_voters.len()>128||
        new_voters.iter().any(|n|!id(n))||votes.iter().any(|n|!m.voters.contains(n)&&!new_voters.contains(n))||
        m.voters.intersection(votes).count()<p.quorum(m.voters.len())||
        new_voters.intersection(votes).count()<p.quorum(new_voters.len())||
        m.voters.difference(&new_voters).any(|n|!removed_drained_and_storage_safe.contains(n)){
        return Err("Joint quorum, exact epoch and safe detach required".into());
    }
    Ok(Membership{epoch:m.epoch.checked_add(1).ok_or("Epoch overflow")?,active_generation:m.active_generation,voters:new_voters})
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginArtifact{
    pub version:String,pub abi:u32,pub signer:String,pub os:String,pub arch:String,pub sha256:String,pub roles:BTreeSet<String>,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginPolicy{
    pub id:String,pub active_generation:Generation,pub approved:BTreeMap<Generation,Vec<PluginArtifact>>,
}
fn artifact_valid(a:&PluginArtifact)->bool{
    version(&a.version)&&a.abi>0&&digest(&a.signer)&&digest(&a.sha256)&&matches!(a.os.as_str(),"linux"|"macos"|"windows")&&
    matches!(a.arch.as_str(),"x86_64"|"aarch64")&&!a.roles.is_empty()&&a.roles.len()<=4&&
    a.roles.iter().all(|r|matches!(r.as_str(),"b-in"|"b-out"|"r-in"|"r-out"))
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize)]
#[serde(rename_all="snake_case")]
pub enum PluginState{Eligible,Missing,Unverified,UpdateRequired,Incompatible,RoleDenied}
/// Local package signature, authorization and revocation checks must have
/// passed independently. Cluster compatibility never overrides local policy.
pub fn plugin_state(p:&PluginPolicy,observed:Option<&PluginArtifact>,local_verified:bool,role:&str)->Res<PluginState>{
    if !id(&p.id)||p.active_generation==0||!p.approved.contains_key(&p.active_generation)||p.approved.len()>128||
        p.approved.iter().any(|(g,a)|*g==0||a.is_empty()||a.len()>256||a.iter().any(|a|!artifact_valid(a))){
        return Err("Invalid plugin compatibility policy".into());
    }
    let Some(o)=observed else{return Ok(PluginState::Missing);};
    if !local_verified||!artifact_valid(o){return Ok(PluginState::Unverified);}
    let mut found=None;
    for (g,items) in &p.approved{
        if items.iter().any(|a|a.version==o.version&&a.abi==o.abi&&a.signer==o.signer&&a.os==o.os&&a.arch==o.arch&&a.sha256==o.sha256&&a.roles==o.roles){
            if found.replace(*g).is_some(){return Err("Ambiguous plugin compatibility generation".into());}
        }
    }
    Ok(match found{
        Some(g) if g<p.active_generation=>PluginState::UpdateRequired,
        Some(g) if g==p.active_generation=>if o.roles.contains(role){PluginState::Eligible}else{PluginState::RoleDenied},
        _=>PluginState::Incompatible,
    })
}
/// Offline/suspended nodes may only execute independently authorized backup
/// jobs when source, credentials, destination and metadata are local-owned
/// and the job has no shared lease, namespace, catalog, or Vault dependency.
#[derive(Clone,Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalBackupProof{
    pub backup_only:bool,pub source_self_sufficient:bool,pub credentials_local:bool,
    pub destination_exclusive:bool,pub metadata_local:bool,pub local_plugin_verified:bool,
    pub independent_namespace:bool,pub cluster_dependencies:bool,
}
pub fn standalone_allowed(p:&LocalBackupProof)->bool{
    p.backup_only&&p.source_self_sufficient&&p.credentials_local&&p.destination_exclusive&&p.metadata_local&&
    p.local_plugin_verified&&p.independent_namespace&&!p.cluster_dependencies
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize)]
#[serde(rename_all="snake_case")]
pub enum AlertLevel{Warning,Blocking}
#[derive(Clone,Debug,PartialEq,Eq,Serialize)]
pub struct Alert{pub code:&'static str,pub node:String,pub plugin:Option<String>,pub level:AlertLevel}
pub fn alerts(d:&Decision,plugins:&BTreeMap<(String,String),PluginState>)->Vec<Alert>{
    let mut out=Vec::new();
    for (n,s) in &d.nodes{
        let (code,level)=match s{
            NodeState::UpgradeRequired=>("server_update_required",AlertLevel::Blocking),
            NodeState::UpgradeWaiting=>("server_version_waiting_for_quorum",AlertLevel::Blocking),
            NodeState::UnknownRelease=>("server_version_unapproved",AlertLevel::Blocking),
            NodeState::NoQuorum=>("cluster_no_quorum",AlertLevel::Blocking),
            NodeState::Unavailable=>("node_unavailable",AlertLevel::Warning),
            NodeState::Unfenced=>("writer_fence_required",AlertLevel::Blocking),
            _=>continue,
        };out.push(Alert{code,node:n.clone(),plugin:None,level});
    }
    for ((n,id),s) in plugins{
        let code=match s{PluginState::Eligible=>continue,PluginState::Missing=>"plugin_missing",
            PluginState::Unverified=>"plugin_unverified",PluginState::UpdateRequired=>"plugin_update_required",
            PluginState::Incompatible=>"plugin_incompatible",PluginState::RoleDenied=>"plugin_role_denied"};
        out.push(Alert{code,node:n.clone(),plugin:Some(id.clone()),level:AlertLevel::Blocking});
    }out
}
/// Default tuning parameters, deliberately conservative. Exact compatible
/// release generations must be independently approved by the operator.
impl Default for Policy{
    fn default()->Self{Self{minimum_voters:3,heartbeat_ttl_secs:90,upgrade_stable_secs:30,
        repair_grace_secs:180,rebalance_stable_secs:600,max_repair_jobs:2,
        max_repair_bytes_per_sec:64*1024*1024,releases:BTreeMap::new()}}
}
/// Do not start repairs during a transient heartbeat flap or rebalance before
/// the returning/new topology is stable. Time comes from the trusted DB.
pub fn repair_due(p:&Policy,now:u64,unavailable_since:u64)->Res<bool>{
    p.validate()?;Ok(now.checked_sub(unavailable_since).ok_or("Future failure observation")?>=p.repair_grace_secs)
}
pub fn rebalance_due(p:&Policy,now:u64,topology_stable_since:u64)->Res<bool>{
    p.validate()?;Ok(now.checked_sub(topology_stable_since).ok_or("Future topology observation")?>=p.rebalance_stable_secs)
}
/// Alert keys have no user content or credential values. A durable outbox
/// must persist delivery status; this function only determines which alerts
/// are new, changed or resolved. An SMTP error must never clear a blocker.
#[derive(Clone,Debug,PartialEq,Eq,Serialize)]
pub struct AlertDelta{pub opened:Vec<Alert>,pub resolved:Vec<Alert>}
pub fn alert_delta(previous:&[Alert],current:&[Alert])->AlertDelta{
    AlertDelta{
        opened:current.iter().filter(|a|!previous.contains(a)).cloned().collect(),
        resolved:previous.iter().filter(|a|!current.contains(a)).cloned().collect(),
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn policy()->Policy{Policy{minimum_voters:3,heartbeat_ttl_secs:90,upgrade_stable_secs:30,repair_grace_secs:180,
        rebalance_stable_secs:600,max_repair_jobs:2,max_repair_bytes_per_sec:64*1024*1024,
        releases:[("0.1.0".into(),1),("0.1.1".into(),1),("0.2.0".into(),2),("0.3.0".into(),3)].into()}}
    fn membership(n:usize)->Membership{Membership{epoch:1,active_generation:1,voters:(0..n).map(|i|format!("n{i}")).collect()}}
    fn obs(n:usize,new:usize)->Vec<Observation>{(0..n).map(|i|Observation{node:format!("n{i}"),release:if i<new{"0.2.0"}else{"0.1.1"}.into(),
        boot_id:format!("boot{i}"),last_seen:100,compatible_since:50,draining:false,previous_writer_fenced:true}).collect()}
    #[test]fn rolling_upgrade_fences_and_never_downgrades(){
        let p=policy();let m=membership(5);
        let d=decide(&p,&m,&obs(5,2),100).unwrap();assert_eq!(d.eligible_voters.len(),3);assert_eq!(d.nodes["n0"],NodeState::UpgradeWaiting);
        let o=obs(5,3);let d=decide(&p,&m,&o,100).unwrap();assert_eq!(d.proposed_generation,Some(2));assert!(d.eligible_voters.is_empty());
        assert!(next_generation(&p,&m,&o,100,false).is_err());
        let next=next_generation(&p,&m,&o,100,true).unwrap().unwrap();assert_eq!(next.epoch,2);
        let d=decide(&p,&next,&o,100).unwrap();assert_eq!(d.eligible_voters.len(),3);assert_eq!(d.nodes["n4"],NodeState::UpgradeRequired);
        let d=decide(&p,&next,&obs(5,2),100).unwrap();assert!(d.eligible_voters.is_empty());assert_eq!(d.proposed_generation,None);
    }
    #[test]fn majority_and_stability(){
        let p=policy();let m=membership(7);assert_eq!(p.quorum(7),4);
        assert!(decide(&p,&m,&obs(7,3),100).unwrap().proposed_generation.is_none());
        let mut o=obs(7,4);o[0].compatible_since=90;
        assert!(decide(&p,&m,&o,100).unwrap().proposed_generation.is_none());
        o[0].compatible_since=50;o[1].previous_writer_fenced=false;
        assert!(decide(&p,&m,&o,100).unwrap().proposed_generation.is_none());
        o[1].previous_writer_fenced=true;assert_eq!(decide(&p,&m,&o,100).unwrap().proposed_generation,Some(2));
        assert!(decide(&p,&m,&o,191).unwrap().eligible_voters.is_empty());
    }
    #[test]
    fn silence_or_disjoint_health_intervals_cannot_complete_an_upgrade() {
        let p=policy();
        let m=membership(5);
        let mut o=obs(5,3);
        o[0].compatible_since=90;
        assert_eq!(decide(&p,&m,&o,130).unwrap().proposed_generation,None);
        // All three separately have 30 seconds, but no common 30 seconds.
        o[0].last_seen=120;
        assert_eq!(decide(&p,&m,&o,130).unwrap().proposed_generation,None);
        o[1].last_seen=120;
        o[2].last_seen=120;
        assert_eq!(decide(&p,&m,&o,130).unwrap().proposed_generation,Some(2));
        // A restart resets the trusted stability window.
        o[1].boot_id="restarted".into();
        o[1].compatible_since=120;
        assert_eq!(decide(&p,&m,&o,130).unwrap().proposed_generation,None);
    }

    #[test]
    fn every_three_five_seven_voter_partition_fences_minorities_and_stale_writers() {
        let p=policy();
        let mut cases=0;
        for (n,needed) in [(3,3),(5,3),(7,4)] {
            let m=membership(n);
            for mask in 0..(1usize<<n) {
                let left=|i:usize|mask&(1<<i)!=0;
                let all=obs(n,0);
                let mut admitted=0;
                for side in [true,false] {
                    let subset:Vec<_>=all.iter().enumerate()
                        .filter(|(i,_)|left(*i)==side).map(|(_,o)|o.clone()).collect();
                    let d=decide(&p,&m,&subset,100).unwrap();
                    assert_eq!(d.quorum,needed);
                    assert_eq!(d.eligible_voters.len(),if subset.len()>=needed{subset.len()}else{0});
                    admitted+=usize::from(!d.eligible_voters.is_empty());
                }
                assert!(admitted<=1);
                let mut rolling=all.clone();
                for (i,o) in rolling.iter_mut().enumerate() {
                    if left(i){o.release="0.2.0".into();}
                }
                let can_upgrade=mask.count_ones() as usize>=needed;
                let proposed=decide(&p,&m,&rolling,100).unwrap();
                assert_eq!(proposed.proposed_generation,can_upgrade.then_some(2));
                assert_eq!(next_generation(&p,&m,&rolling,100,false).is_err(),can_upgrade);
                if let Some(next)=next_generation(&p,&m,&rolling,100,true).unwrap(){
                    assert_eq!(next.epoch,m.epoch+1);
                    assert!(proposed.eligible_voters.is_empty());
                    assert!(decide(&p,&next,&all,100).unwrap().eligible_voters.is_empty());
                    let resumed=decide(&p,&next,&rolling,100).unwrap();
                    assert_eq!(resumed.eligible_voters.len(),mask.count_ones() as usize);
                    assert!(next_generation(&p,&next,&all,100,true).unwrap().is_none());
                }
                cases+=1;
            }
        }
        assert_eq!(cases,168);
    }

    #[test]fn joint_membership_and_no_heartbeat_reenrollment(){
        let p=policy();let m=membership(5);let mut n=m.voters.clone();n.remove("n4");n.insert("n5".into());
        let votes:BTreeSet<String>=["n0","n1","n2"].into_iter().map(str::to_owned).collect();
        assert!(membership_change(&p,&m,n.clone(),&votes,1,&BTreeSet::new()).is_err());
        let safe=["n4".to_owned()].into();assert!(membership_change(&p,&m,n.clone(),&votes,0,&safe).is_err());
        let next=membership_change(&p,&m,n,&votes,1,&safe).unwrap();
        let d=decide(&p,&next,&obs(5,0),100).unwrap();assert_eq!(d.nodes["n4"],NodeState::NotMember);
    }
    #[test]fn compatible_versions_and_exact_plugin_authority(){
        let a=PluginArtifact{version:"1.0.0".into(),abi:1,signer:"a".repeat(64),os:"linux".into(),arch:"x86_64".into(),sha256:"b".repeat(64),roles:["b-in".into()].into()};
        let mut b=a.clone();b.version="1.1.0".into();b.arch="aarch64".into();b.sha256="c".repeat(64);
        let mut old=a.clone();old.version="0.9.0".into();
        let p=PluginPolicy{id:"sqlite".into(),active_generation:2,approved:[(1,vec![old.clone()]),(2,vec![a.clone(),b.clone()])].into()};
        assert_eq!(plugin_state(&p,Some(&a),true,"b-in").unwrap(),PluginState::Eligible);
        assert_eq!(plugin_state(&p,Some(&b),true,"b-in").unwrap(),PluginState::Eligible);
        assert_eq!(plugin_state(&p,Some(&old),true,"b-in").unwrap(),PluginState::UpdateRequired);
        assert_eq!(plugin_state(&p,Some(&b),false,"b-in").unwrap(),PluginState::Unverified);
        assert_eq!(plugin_state(&p,Some(&a),true,"r-out").unwrap(),PluginState::RoleDenied);
        b.sha256="d".repeat(64);assert_eq!(plugin_state(&p,Some(&b),true,"b-in").unwrap(),PluginState::Incompatible);
    }
    #[test]fn repair_hysteresis_and_alert_dedup(){
        let p=policy();assert!(!repair_due(&p,179,0).unwrap());assert!(repair_due(&p,180,0).unwrap());
        assert!(!rebalance_due(&p,599,0).unwrap());assert!(rebalance_due(&p,600,0).unwrap());
        assert!(repair_due(&p,1,2).is_err());
        let a=alerts(&decide(&p,&membership(5),&obs(5,2),100).unwrap(),&BTreeMap::new());
        assert!(!alert_delta(&[],&a).opened.is_empty());
        assert!(alert_delta(&a,&a).opened.is_empty());
        assert_eq!(alert_delta(&a,&[]).resolved,a);
    }
    #[test]fn local_only_and_blocking_alerts(){
        let mut p=LocalBackupProof{backup_only:true,source_self_sufficient:true,credentials_local:true,destination_exclusive:true,
            metadata_local:true,local_plugin_verified:true,independent_namespace:true,cluster_dependencies:false};
        assert!(standalone_allowed(&p));p.cluster_dependencies=true;assert!(!standalone_allowed(&p));
        let d=decide(&policy(),&membership(5),&obs(5,2),100).unwrap();
        assert!(alerts(&d,&BTreeMap::new()).iter().any(|a|a.level==AlertLevel::Blocking&&a.code=="server_version_waiting_for_quorum"));
    }
}
