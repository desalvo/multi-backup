//! Bounded, namespace-scoped manifest backup. No remote writes or Secret API.
use crate::{chunk_store::{BackupKind,LogicalBackup,Store},execution_policy::ExecutionLimits};
use serde::Deserialize;
use serde_json::{Value,json};
use std::{io::{Read,Cursor},path::Path,time::Duration,collections::HashSet};
use url::Url;
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const MAX_RESPONSE:usize=4*1024*1024;
const MAX_TOTAL:usize=16*1024*1024;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config{
    pub endpoint:String,
    pub namespace:String,
    pub token_file:std::path::PathBuf,
    pub resources:Vec<String>,
    #[serde(default)] pub limits:ExecutionLimits,
}
fn namespace(s:&str)->bool{
    !s.is_empty()&&s.len()<=63&&s.as_bytes()[0].is_ascii_alphanumeric()&&
    s.as_bytes()[s.len()-1].is_ascii_alphanumeric()&&
    s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'-')
}
fn resource(r:&str)->Option<(&'static str,&'static str,&'static str)>{
    match r{
        "deployments"=>Some(("apis/apps/v1","Deployment","DeploymentList")),
        "statefulsets"=>Some(("apis/apps/v1","StatefulSet","StatefulSetList")),
        "services"=>Some(("api/v1","Service","ServiceList")),
        "persistentvolumeclaims"=>Some(("api/v1","PersistentVolumeClaim","PersistentVolumeClaimList")),
        "routes"=>Some(("apis/route.openshift.io/v1","Route","RouteList")),
        "virtualmachines"=>Some(("apis/kubevirt.io/v1","VirtualMachine","VirtualMachineList")),
        _=>None
    }
}
impl Config{
    pub fn load(p:&Path)->Result<Self>{
        let bytes=Zeroizing::new(crate::protected_config::read_owner_only(p,32768)?);
        let c:Self=serde_json::from_slice(&bytes)?;c.validate()?;Ok(c)
    }
    fn validate(&self)->Result<()>{
        let u=Url::parse(&self.endpoint)?;
        if u.scheme()!="https"||u.host_str().is_none()||u.path()!="/"||
           !u.username().is_empty()||u.password().is_some()||u.query().is_some()||u.fragment().is_some(){
            return Err("Cluster API requires a trusted bare HTTPS origin".into());
        }
        if !namespace(&self.namespace)||!self.token_file.is_absolute()||self.resources.is_empty()||
           self.resources.len()>6||self.resources.iter().any(|r|resource(r).is_none())||
           self.resources.iter().collect::<HashSet<_>>().len()!=self.resources.len(){
            return Err("Invalid explicit namespace, private token path or resource allowlist".into());
        }
        self.limits.validate()?;
        if self.limits.threads_per_job!=1||self.limits.max_concurrent_jobs!=1{
            return Err("Cluster manifest backup requires explicit single job/thread limits".into());
        }
        Ok(())
    }
}
fn validate_list(raw:&[u8],ns:&str,r:&str)->Result<Value>{
    let (_,kind,list_kind)=resource(r).ok_or("Forbidden resource")?;
    let v:Value=serde_json::from_slice(raw)?;
    if v["kind"].as_str()!=Some(list_kind)||v["metadata"]["resourceVersion"].as_str().filter(|x|!x.is_empty()).is_none()||
       v["metadata"]["continue"].as_str().is_some_and(|x|!x.is_empty()){
        return Err("Missing resourceVersion or incomplete paginated response; narrow namespace".into());
    }
    let items=v["items"].as_array().ok_or("Missing resource list")?;
    if items.len()>100||items.iter().any(|o|o["kind"].as_str().is_some_and(|k|k!=kind)||o["metadata"]["namespace"].as_str()!=Some(ns)){
        return Err("Resource list does not match exact namespace/kind or bounded count".into());
    }
    Ok(v)
}
pub fn backup(c:&Config,root:&Path,identity:&Path,label:&str)->Result<LogicalBackup>{
    c.validate()?;c.limits.check_host()?;
    let secret=Zeroizing::new(crate::protected_config::read_owner_only(&c.token_file,16384)?);
    let token=std::str::from_utf8(&secret)?.trim();
    if token.is_empty()||!token.bytes().all(|b|b.is_ascii_graphic()){return Err("Invalid API token".into());}
    let auth=Zeroizing::new(format!("Bearer {token}"));
    let client=ureq::AgentBuilder::new().redirects(0).timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30)).timeout(Duration::from_secs(90)).build();
    let mut budget=crate::execution_policy::StreamBudget::new(c.limits.max_transfer_bytes_per_sec)?;
    let mut lists=serde_json::Map::new();let mut total=0usize;
    for r in &c.resources{
        c.limits.check_host()?;
        let (prefix,_,_)=resource(r).ok_or("Forbidden resource")?;
        let mut u=Url::parse(&c.endpoint)?;
        u.set_path(&format!("/{prefix}/namespaces/{}/{r}",c.namespace));
        u.set_query(Some("limit=100"));
        let response=client.get(u.as_str()).set("Authorization",&auth).set("Accept","application/json")
            .call().map_err(|_|"Cluster resource GET rejected, TLS untrusted or API unavailable")?;
        if response.status()!=200{return Err("Unexpected cluster API status".into());}
        let mut input=response.into_reader();let mut raw=Zeroizing::new(Vec::new());
        let mut buf=[0u8;65536];
        loop{
            let n=budget.read(&mut input,&mut buf)?;
            if n==0{break;}
            if raw.len()+n>MAX_RESPONSE||total+n>MAX_TOTAL{return Err("Cluster manifest export exceeds bounded size".into());}
            raw.extend_from_slice(&buf[..n]);total+=n;
        }
        lists.insert(r.clone(),validate_list(&raw,&c.namespace,r)?);
    }
    let bundle=json!({"schema":1,"namespace":c.namespace,"resource_lists":lists,
      "scope":"namespaced manifests only; no Secret API, PVC bytes, VM disks or consistent cluster snapshot"});
    let bytes=Zeroizing::new(serde_json::to_vec(&bundle)?);
    let store=Store::open(root,identity)?;
    let snapshot=store.backup_stream(identity,label,&format!("cluster/{}",c.namespace),
       "resource-lists.json",&mut Cursor::new(bytes.as_slice()),BackupKind::Full,None,||Ok(()))?;
    if !store.verify(identity,&snapshot.id)?.healthy{return Err("Cluster export verification failed".into());}
    Ok(snapshot)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn allowlist_and_namespace(){
        assert!(namespace("example-1"));assert!(!namespace("../default"));
        for r in ["secrets","pods/exec","../nodes","customresourcedefinitions"]{assert!(resource(r).is_none());}
        assert!(resource("virtualmachines").is_some());assert!(resource("routes").is_some());
    }
    #[test]fn validate_scoped_complete_list(){
        let good=json!({"kind":"VirtualMachineList","metadata":{"resourceVersion":"123"},"items":[{"kind":"VirtualMachine","metadata":{"namespace":"demo"}}]});
        assert!(validate_list(&serde_json::to_vec(&good).unwrap(),"demo","virtualmachines").is_ok());
        assert!(validate_list(&serde_json::to_vec(&good).unwrap(),"other","virtualmachines").is_err());
        let mut incomplete=good;incomplete["metadata"]["continue"]=json!("next");
        assert!(validate_list(&serde_json::to_vec(&incomplete).unwrap(),"demo","virtualmachines").is_err());
    }
}
