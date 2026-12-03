//! Replica-aware cross-plugin backup placement. A job may run on any replica
//! only when the data store is explicitly registered as SHARED. Otherwise it
//! is pinned to the one replica owning the local filesystem; other replicas
//! still advertise the job and store metadata through the common registry.
use crate::execution_policy::ExecutionLimits;
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,HashMap,HashSet};

#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="snake_case")]
pub enum StorageVisibility {Shared,NodeLocal}
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="snake_case")]
pub enum SourceTransport {ServerLocal,SshAgentless,ManagedAgentPull,ManagedAgentPush}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StorageLocation{
    pub storage_id:String,
    pub backend:String,
    pub visibility:StorageVisibility,
    /// Required for node_local and forbidden for shared.
    pub owner_replica:Option<String>,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replica {
    pub id:String,
    pub healthy:bool,
    pub max_concurrent_jobs:u16,
    pub currently_running_jobs:u16,
    /// Storage capability is an *explicitly registered* ID, not an inferred
    /// mount path. Server must verify the claimed storage before registration.
    pub accessible_storage_ids:Vec<String>,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupWork {
    pub id:String,
    pub plugin_id:String,
    pub storage_id:String,
    pub transport:SourceTransport,
    pub limits:ExecutionLimits,
    /// A single AFS volume dump cannot be partitioned into multiple workers.
    /// Independent volumes or archive partitions are separate jobs.
    #[serde(default)] pub splittable:bool,
}
#[derive(Clone,Debug,Serialize)]
pub struct Assignment {
    pub job_id:String,
    pub replica_id:String,
    pub threads:u16,
    pub storage_id:String,
    pub transport:SourceTransport,
}
fn identifier(s:&str)->bool{
    !s.is_empty()&&s.len()<=128&&
    s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))
}
impl StorageLocation{
    pub fn validate(&self)->Result<(),String>{
        if !identifier(&self.storage_id)||!identifier(&self.backend){
            return Err("Invalid storage registry ID/backend".into());
        }
        match (self.visibility,&self.owner_replica){
            (StorageVisibility::Shared,None)=>Ok(()),
            (StorageVisibility::NodeLocal,Some(n)) if identifier(n)=>Ok(()),
            _=>Err("Shared storage must be explicitly shared; local storage requires exactly one owner replica".into()),
        }
    }
    pub fn eligible(&self,replica:&Replica)->bool{
        replica.healthy && replica.accessible_storage_ids.contains(&self.storage_id) &&
        match self.visibility {
            StorageVisibility::Shared=>true,
            StorageVisibility::NodeLocal=>self.owner_replica.as_deref()==Some(&replica.id),
        }
    }
}
/// Greedy least-loaded placement with stable tie-breakers. Admission only;
/// durable claims in a multi-replica cluster must use the PostgreSQL lease
/// implementation, never this in-memory allocation as a distributed lock.
pub fn plan(jobs:&[BackupWork],nodes:&[Replica],storages:&[StorageLocation])
    ->Result<Vec<Assignment>,String>{
    let mut registered=HashMap::new();
    for location in storages{
        location.validate()?;
        if registered.insert(location.storage_id.as_str(),location).is_some(){
            return Err("Duplicate storage ID".into());
        }
    }
    let mut slots=BTreeMap::new();
    let mut nodes_by_id=HashMap::new();
    for node in nodes{
        if !identifier(&node.id)||node.max_concurrent_jobs==0||
           node.currently_running_jobs>node.max_concurrent_jobs||
           nodes_by_id.insert(node.id.as_str(),node).is_some(){
            return Err("Invalid replica capacity/identity".into());
        }
        slots.insert(node.id.clone(),node.currently_running_jobs);
    }
    let mut selected=Vec::new();let mut ids=HashSet::new();
    for job in jobs{
        if !identifier(&job.id)||!identifier(&job.plugin_id)||
           !ids.insert(job.id.as_str()){return Err("Invalid/duplicate backup job ID".into());}
        job.limits.validate()?;
        let store=registered.get(job.storage_id.as_str())
            .ok_or("Backup references unregistered storage")?;
        let placement=nodes.iter().filter(|node|{
            if !store.eligible(node){return false;}
            slots.get(&node.id).copied().unwrap_or(u16::MAX)<node.max_concurrent_jobs
        }).min_by(|a,b|{
            // Normalize utilization to avoid packing all jobs on the biggest node
            let a_jobs=*slots.get(&a.id).unwrap_or(&a.max_concurrent_jobs) as u32;
            let b_jobs=*slots.get(&b.id).unwrap_or(&b.max_concurrent_jobs) as u32;
            (a_jobs*b.max_concurrent_jobs as u32)
                .cmp(&(b_jobs*a.max_concurrent_jobs as u32))
                .then_with(||a.id.cmp(&b.id))
        });
        if let Some(replica)=placement{
            *slots.get_mut(&replica.id).ok_or("Unknown replica capacity")?+=1;
            selected.push(Assignment{job_id:job.id.clone(),replica_id:replica.id.clone(),
                threads:job.limits.threads_per_job,
                storage_id:job.storage_id.clone(),transport:job.transport});
        }
    }
    Ok(selected)
}
#[cfg(test)]
mod tests{
    use super::*;
    fn j(id:&str,store:&str)->BackupWork{
        BackupWork{id:id.into(),plugin_id:"afs".into(),storage_id:store.into(),
            transport:SourceTransport::ManagedAgentPull,
            limits:ExecutionLimits::default(),splittable:false}
    }
    fn n(id:&str)->Replica{
        Replica{id:id.into(),healthy:true,max_concurrent_jobs:3,
            currently_running_jobs:0,
            accessible_storage_ids:vec!["s3-data".into(),"local-a".into()]}
    }
    #[test]fn shared_jobs_balance_but_local_jobs_pin(){
        let stores=vec![
            StorageLocation{storage_id:"s3-data".into(),backend:"s3".into(),
                visibility:StorageVisibility::Shared,owner_replica:None},
            StorageLocation{storage_id:"local-a".into(),backend:"posix".into(),
                visibility:StorageVisibility::NodeLocal,owner_replica:Some("replica-a".into())}
        ];
        let nodes=vec![n("replica-a"),n("replica-b")];
        let jobs=vec![j("j0","s3-data"),j("j1","s3-data"),j("j2","local-a")];
        let result=plan(&jobs,&nodes,&stores).unwrap();
        assert_eq!(result[0].replica_id,"replica-a");
        assert_eq!(result[1].replica_id,"replica-b");
        assert_eq!(result[2].replica_id,"replica-a");
        assert_eq!(result[2].threads,4);
    }
    #[test]fn refuse_unregistered_or_ambiguous_storage(){
        let jobs=[j("first","local-a")];
        let a=StorageLocation{storage_id:"local-a".into(),backend:"posix".into(),
            visibility:StorageVisibility::NodeLocal,owner_replica:Some("replica-a".into())};
        let mut b=a.clone();b.owner_replica=None;
        assert!(plan(&jobs,&[n("replica-a")],&[b]).is_err());
        assert!(plan(&jobs,&[n("replica-a")],&[]).is_err());
        let result=plan(&jobs,&[n("replica-b")],&[a]).unwrap();
        assert!(result.is_empty(),"Never schedule locally pinned volumes on a different node");
    }
}
/// Exact version and publisher pin, with a binary digest for every permitted
/// OS/CPU target. Different architectures may have different signed binaries.
/// This input must originate from the trusted server, never a remote user.
#[derive(Clone,Debug)]
pub struct PluginRequirement{
    pub version:String,pub signer:String,pub role:String,
    pub target_digests:BTreeMap<(String,String),String>,
}
fn hex_digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
impl PluginRequirement{
    fn matches(&self,id:&str,inventory:&crate::dynamic_plugins::Inventory)->bool{
        if inventory.rejected!=0||!matches!(self.role.as_str(),"b-in"|"b-out"|"r-in"|"r-out")||
            !hex_digest(&self.signer){return false}
        let Some(installed)=inventory.modules.get(id) else{return false};
        let m=&installed.manifest;
        m.id==id&&m.version==self.version&&installed.signer==self.signer&&
            m.abi==crate::dynamic_plugins::ABI&&m.roles.contains(&self.role)&&
            self.target_digests.get(&(m.os.clone(),m.arch.clone())).is_some_and(|d|hex_digest(d)&&d==&m.sha256)
    }
}
/// Capability-aware planning foundation. Only authenticated, fresh,
/// enabled/verified node advertisements should reach this function.
/// It does not claim distributed fencing or authorize actual execution.
pub fn plan_external(jobs:&[BackupWork],nodes:&[Replica],storages:&[StorageLocation],
    requirements:&BTreeMap<String,PluginRequirement>,
    advertised:&BTreeMap<String,crate::dynamic_plugins::Inventory>)->Result<Vec<Assignment>,String>{
    // Validate all node and storage metadata even if no provider qualifies.
    plan(&[],nodes,storages)?;
    let mut nodes=nodes.to_vec();let mut result=Vec::new();let mut ids=HashSet::new();
    for job in jobs{
        if !ids.insert(job.id.as_str()){return Err("Duplicate external job ID".into())}
        let requirement=requirements.get(&job.id).ok_or("Missing exact external plugin requirement")?;
        let candidates:Vec<_>=nodes.iter().filter(|n|
            advertised.get(&n.id).is_some_and(|i|requirement.matches(&job.plugin_id,i))).cloned().collect();
        let assignment=plan(std::slice::from_ref(job),&candidates,storages)?;
        if let Some(item)=assignment.into_iter().next(){
            let node=nodes.iter_mut().find(|n|n.id==item.replica_id).ok_or("Unknown assigned node")?;
            node.currently_running_jobs+=1;
            result.push(item);
        }
    }
    Ok(result)
}
#[cfg(test)]
mod external_tests{
    use super::*;
    use crate::dynamic_plugins::{Installed,Inventory,Manifest};
    fn node(id:&str)->Replica{Replica{id:id.into(),healthy:true,max_concurrent_jobs:2,
        currently_running_jobs:0,accessible_storage_ids:vec!["shared".into()]}}
    fn inventory(arch:&str,digest:&str,version:&str)->Inventory{
        Inventory{modules:BTreeMap::from([("external-test".into(),Installed{
            signer:"c".repeat(64),manifest:Manifest{id:"external-test".into(),version:version.into(),
            abi:crate::dynamic_plugins::ABI,os:"linux".into(),arch:arch.into(),library:"plugin.so".into(),
            sha256:digest.repeat(64),roles:vec!["b-in".into()]}})]),rejected:0}
    }
    #[test]fn exact_capability_excludes_missing_wrong_version_and_wrong_binary(){
        let storage=[StorageLocation{storage_id:"shared".into(),backend:"posix".into(),
            visibility:StorageVisibility::Shared,owner_replica:None}];
        let job=BackupWork{id:"job".into(),plugin_id:"external-test".into(),storage_id:"shared".into(),
            transport:SourceTransport::ServerLocal,limits:ExecutionLimits::default(),splittable:false};
        let req=BTreeMap::from([("job".into(),PluginRequirement{version:"0.1.1".into(),signer:"c".repeat(64),
            role:"b-in".into(),target_digests:BTreeMap::from([(("linux".into(),"aarch64".into()),"a".repeat(64)),
                (("linux".into(),"x86_64".into()),"b".repeat(64))])})]);
        let nodes=[node("a-missing"),node("b-wrong-version"),node("c-wrong-binary"),node("d-arm"),node("e-x86")];
        let mut ads=BTreeMap::from([("b-wrong-version".into(),inventory("aarch64","a","0.1.0")),
            ("c-wrong-binary".into(),inventory("x86_64","f","0.1.1")),("d-arm".into(),inventory("aarch64","a","0.1.1")),
            ("e-x86".into(),inventory("x86_64","b","0.1.1"))]);
        assert_eq!(plan_external(&[job.clone()],&nodes,&storage,&req,&ads).unwrap()[0].replica_id,"d-arm");
        ads.remove("d-arm");
        assert_eq!(plan_external(&[job.clone()],&nodes,&storage,&req,&ads).unwrap()[0].replica_id,"e-x86");
        ads.remove("e-x86");
        assert!(plan_external(&[job],&nodes,&storage,&req,&ads).unwrap().is_empty());
    }
}
