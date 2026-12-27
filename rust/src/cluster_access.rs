//! Cluster-wide identity/authorization policy. Trusted registry snapshots
//! only: never accept a grant or resource owner from a browser request.
//! Control-plane privileges do not confer data-plane privileges.
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet};
type Res<T>=Result<T,String>;
fn id(s:&str)->bool{!s.is_empty()&&s.len()<=128&&s!="."&&s!=".."&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
fn alias(s:&str)->bool{id(s)&&s.bytes().all(|b|!b.is_ascii_uppercase())}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub struct Server{
    /// Immutable registry ID, not hostname, alias, or storage placement.
    pub id:String,pub alias:String,pub site:String,
    /// Explicit accountable administrators, enrolled by trusted control plane.
    pub administrators:BTreeSet<String>,
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub struct Site{
    pub id:String,pub alias:String,
    /// Explicit site-wide grant. A join must not silently expand this pool.
    pub administrators:BTreeSet<String>,
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub struct Registry{
    pub cluster_id:String,pub revision:u64,
    pub principals:BTreeSet<String>,
    pub cluster_admins:BTreeSet<String>,
    pub sites:BTreeMap<String,Site>,
    pub servers:BTreeMap<String,Server>,
    pub detached:BTreeSet<String>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ControlAction{ViewTopology,ManageServer,ManageCluster,ManageClusterAdmins,ManageSiteAdmins}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub struct Resource{
    pub id:String,pub owner:String,pub owner_server:String,
    /// Namespace owner remains stable during physical migration/EC repair.
    pub namespace:String,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum DataAction{List,ReadMetadata,Backup,Restore,Export,Purge,ReadCredential}
impl Registry{
    pub fn bootstrap(cluster:&str,founder:&str,server:Server,site:Site)->Res<Self>{
        if server.administrators.len()!=1||!server.administrators.contains(founder)||
           !site.administrators.is_subset(&server.administrators)||server.site!=site.id{
            return Err("Bootstrap must bind initial local admin and explicit site".into());
        }
        let r=Self{cluster_id:cluster.into(),revision:1,principals:[founder.into()].into(),
            cluster_admins:[founder.into()].into(),sites:[(site.id.clone(),site)].into(),
            servers:[(server.id.clone(),server)].into(),detached:BTreeSet::new()};
        r.validate()?;Ok(r)
    }
    pub fn validate(&self)->Res<()>{
        if !id(&self.cluster_id)||self.revision==0||self.principals.is_empty()||self.principals.len()>100000||
           self.principals.iter().any(|p|!id(p))||self.cluster_admins.is_empty()||
           !self.cluster_admins.is_subset(&self.principals)||self.servers.len()>4096||self.sites.len()>4096||
           self.detached.iter().any(|n|!id(n)||self.servers.contains_key(n)){
            return Err("Invalid cluster identity or administrator registry".into());
        }
        let mut aliases=BTreeSet::new();let mut site_aliases=BTreeSet::new();
        for (k,s) in &self.sites{
            if k!=&s.id||!id(k)||!alias(&s.alias)||!site_aliases.insert(&s.alias)||
               !s.administrators.is_subset(&self.principals){return Err("Invalid site or duplicate alias".into());}
        }
        for (k,n) in &self.servers{
            if k!=&n.id||!id(k)||!alias(&n.alias)||!aliases.insert(&n.alias)||!self.sites.contains_key(&n.site)||
               n.administrators.is_empty()||!n.administrators.is_subset(&self.principals){
                return Err("Invalid server, duplicate alias or administrator".into());
            }
        }
        Ok(())
    }
    fn site_admin(&self,actor:&str,site:&str)->bool{
        self.principals.contains(actor)&&(self.sites.get(site).is_some_and(|s|s.administrators.contains(actor))||
            self.servers.values().any(|s|s.site==site&&s.administrators.contains(actor)))
    }
    fn manages(&self,actor:&str,server:&str)->bool{
        self.servers.get(server).is_some_and(|s|self.site_admin(actor,&s.site))
    }
    pub fn control(&self,actor:&str,action:ControlAction,target:Option<&str>)->bool{
        if self.validate().is_err()||!self.principals.contains(actor){return false;}
        let global=self.cluster_admins.contains(actor);
        match action{
            ControlAction::ViewTopology=>target.is_none(), // sanitized infrastructure topology only
            ControlAction::ManageServer=>target.is_some_and(|s|self.servers.contains_key(s)&&(global||self.manages(actor,s))),
            ControlAction::ManageCluster|ControlAction::ManageClusterAdmins|ControlAction::ManageSiteAdmins=>global&&target.is_none(),
        }
    }
    pub fn data(&self,actor:&str,r:&Resource,action:DataAction)->bool{
        if self.validate().is_err()||!self.principals.contains(actor)||!self.principals.contains(&r.owner)||
           !self.servers.contains_key(&r.owner_server)||!id(&r.id)||!id(&r.namespace){return false;}
        // Cluster admin by itself grants NO backup metadata or content.
        // Credential material is never exposed by the UI, even to its owner.
        if action==DataAction::ReadCredential{return false;}
        r.owner==actor||self.manages(actor,&r.owner_server)
    }
    /// Authorization at both listing and every object operation. Never fetch
    /// unauthorized labels/paths into the UI and filter client-side.
    pub fn visible<'a>(&self,actor:&str,items:&'a [Resource])->Vec<&'a Resource>{
        items.iter().filter(|r|self.data(actor,r,DataAction::List)).collect()
    }
    fn mutation(&self,actor:&str,revision:u64)->Res<Self>{
        self.validate()?;
        if revision!=self.revision||!self.cluster_admins.contains(actor){return Err("Cluster administrator and current revision required".into());}
        let mut next=self.clone();next.revision=revision.checked_add(1).ok_or("Registry revision overflow")?;Ok(next)
    }
    pub fn set_cluster_admin(&self,actor:&str,revision:u64,principal:&str,enabled:bool)->Res<Self>{
        let mut next=self.mutation(actor,revision)?;
        if !next.principals.contains(principal){return Err("Unknown authenticated principal".into());}
        if enabled{next.cluster_admins.insert(principal.into());}else{next.cluster_admins.remove(principal);}
        next.validate()?;Ok(next)
    }
    pub fn set_site_admin(&self,actor:&str,revision:u64,site:&str,principal:&str,enabled:bool,site_approver:&str)->Res<Self>{
        let mut next=self.mutation(actor,revision)?;
        // Require independent existing site authority for a new data grant.
        // Caller verifies both authenticated approvals, bound to this revision.
        if !next.principals.contains(principal)||!self.site_admin(site_approver,site)||
           (enabled&&site_approver==principal&&!self.site_admin(principal,site)){
            return Err("Known principal and existing site approval required".into());
        }
        let pool=&mut next.sites.get_mut(site).ok_or("Unknown site")?.administrators;
        if enabled{pool.insert(principal.into());}else{pool.remove(principal);}
        next.validate()?;Ok(next)
    }
    /// Explicit approval of the site and server administrator assignment.
    /// Membership/quorum, certificate enrollment and DB synchronization are
    /// separate mandatory control-plane checks, not proven by this function.
    pub fn join(&self,actor:&str,revision:u64,server:Server,approved_site:&str,site_approver:&str)->Res<Self>{
        let mut next=self.mutation(actor,revision)?;
        if server.site!=approved_site||!self.site_admin(site_approver,approved_site)||
           next.detached.contains(&server.id)||next.servers.contains_key(&server.id){
            return Err("Join identity/site mismatch or retired ID".into());
        }
        next.servers.insert(server.id.clone(),server);next.validate()?;Ok(next)
    }
    pub fn rename(&self,actor:&str,revision:u64,server:&str,new_alias:&str)->Res<Self>{
        if !self.control(actor,ControlAction::ManageServer,Some(server))||revision!=self.revision{return Err("Server administrator and current revision required".into());}
        let mut next=self.clone();next.revision=revision.checked_add(1).ok_or("Registry revision overflow")?;
        next.servers.get_mut(server).ok_or("Unknown server")?.alias=new_alias.into();
        next.validate()?;Ok(next)
    }
    /// Cannot detach while resources still logically owned by that server.
    /// Real controller must derive owned_count and storage safety from
    /// durable authoritative state under the membership transaction.
    pub fn detach(&self,actor:&str,revision:u64,server:&str,owned_count:u64,fenced_and_safe:bool)->Res<Self>{
        let mut next=self.mutation(actor,revision)?;
        if !fenced_and_safe||owned_count!=0||next.servers.remove(server).is_none(){return Err("Detach requires fencing, safe storage and resource ownership reconciliation".into());}
        next.detached.insert(server.into());next.validate()?;Ok(next)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn server(id:&str,site:&str,admin:&str)->Server{Server{id:id.into(),alias:id.into(),site:site.into(),administrators:[admin.into()].into()}}
    fn fixture()->Registry{
        let mut r=Registry::bootstrap("cluster","alice",server("n1","rome","alice"),Site{id:"rome".into(),alias:"rome".into(),administrators:["alice".into()].into()}).unwrap();
        r.principals.extend(["bob","carol","dave","eve"].into_iter().map(str::to_owned));
        r.sites.insert("paris".into(),Site{id:"paris".into(),alias:"paris".into(),administrators:["carol".into()].into()});
        r=r.join("alice",r.revision,server("n2","rome","bob"),"rome","alice").unwrap();
        r=r.join("alice",r.revision,server("n3","paris","carol"),"paris","carol").unwrap();
        r
    }
    fn item(server:&str,owner:&str)->Resource{Resource{id:"backup".into(),owner:owner.into(),owner_server:server.into(),namespace:"ns".into()}}
    #[test]fn privacy_is_independent_of_global_control(){
        let r=fixture();let p=item("n3","eve");let q=item("n2","dave");
        assert!(r.control("alice",ControlAction::ManageServer,Some("n3")));
        for action in [DataAction::List,DataAction::ReadMetadata,DataAction::Backup,DataAction::Restore,DataAction::Export,DataAction::Purge]{
            assert!(!r.data("alice",&p,action));assert!(r.data("carol",&p,action));assert!(r.data("eve",&p,action));
            assert!(r.data("alice",&q,action));assert!(r.data("bob",&q,action));assert!(!r.data("eve",&q,action));
        }
        assert!(!r.data("eve",&p,DataAction::ReadCredential));
        assert!(!r.control("bob",ControlAction::ManageServer,Some("n3")));
        assert!(r.control("bob",ControlAction::ManageServer,Some("n1")));
        assert_eq!(r.visible("alice",&[p,q]).len(),1);
    }
    #[test]
    fn metadata_correction_preserves_ownership_after_grant_revocation() {
        let initial = fixture();
        let other = item("n3", "eve");
        let grant = initial.set_site_admin("alice", initial.revision, "paris", "bob", true, "carol").unwrap();
        assert!(grant.data("bob", &other, DataAction::ReadMetadata));
        let revoked = grant.set_site_admin("alice", grant.revision, "paris", "bob", false, "carol").unwrap();
        assert!(revoked.rename("carol", grant.revision, "n3", "corrected").is_err());
        let next = revoked.rename("carol", revoked.revision, "n3", "corrected").unwrap();
        assert_eq!(next.revision, revoked.revision + 1);
        assert_eq!(revoked.servers["n3"].alias, "n3");
        assert_eq!(next.servers["n3"].alias, "corrected");
        for action in [DataAction::List, DataAction::ReadMetadata, DataAction::Export, DataAction::Restore] {
            assert!(!next.data("bob", &other, action));
            assert!(next.data("eve", &other, action));
        }
        assert!(!next.data("eve", &other, DataAction::ReadCredential));
    }
    #[test]fn elevation_and_last_admin(){
        let r=fixture();assert!(r.set_cluster_admin("bob",r.revision,"bob",true).is_err());
        assert!(r.set_cluster_admin("alice",r.revision,"alice",false).is_err());
        let next=r.set_cluster_admin("alice",r.revision,"bob",true).unwrap();
        assert!(next.control("bob",ControlAction::ManageCluster,None));
        assert!(!next.data("bob",&item("n3","eve"),DataAction::Restore));
        assert!(next.set_site_admin("bob",next.revision,"paris","bob",true,"bob").is_err());
        let approved=next.set_site_admin("bob",next.revision,"paris","bob",true,"carol").unwrap();
        assert!(approved.data("bob",&item("n3","eve"),DataAction::Restore));
        assert!(next.set_cluster_admin("alice",r.revision,"bob",false).is_err());
    }
    #[test]fn join_alias_and_detach(){
        let r=fixture();assert!(r.join("alice",r.revision,server("n4","paris","bob"),"rome","alice").is_err());
        assert!(r.join("alice",r.revision,server("n4","paris","alice"),"paris","alice").is_err());
        assert!(r.rename("bob",r.revision,"n2","n1").is_err());
        let next=r.rename("bob",r.revision,"n2","backup-rome-2").unwrap();
        assert_eq!(next.servers["n2"].id,"n2");
        assert!(next.detach("alice",next.revision,"n3",1,true).is_err());
        assert!(next.detach("alice",next.revision,"n3",0,false).is_err());
        let next=next.detach("alice",next.revision,"n3",0,true).unwrap();
        assert!(next.join("alice",next.revision,server("n3","paris","carol"),"paris","carol").is_err());
    }
}
