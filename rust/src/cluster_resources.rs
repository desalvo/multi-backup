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
const MAX_ITEMS:usize=1000;
fn page_size()->u16{100}
fn max_pages()->u16{10}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config{
    pub endpoint:String,
    pub namespace:String,
    pub token_file:std::path::PathBuf,
    pub resources:Vec<String>,
    #[serde(default)] pub limits:ExecutionLimits,
    #[serde(default="page_size")] pub page_size:u16,
    #[serde(default="max_pages")] pub max_pages_per_resource:u16,
    #[serde(default)] pub max_api_requests_per_sec:Option<u16>,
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
        if !(1..=100).contains(&self.page_size)||!(1..=20).contains(&self.max_pages_per_resource)||
           self.max_api_requests_per_sec.is_some_and(|r|!(1..=100).contains(&r)){
            return Err("Invalid API page size, page ceiling or request rate".into());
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
       v["metadata"].get("continue").is_some_and(|x|x.as_str().is_none_or(|s|s.len()>8192)){
        return Err("Missing resourceVersion or invalid continuation token".into());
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
    let client=crate::http_tls::agent_builder().redirects(0).timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30)).timeout(Duration::from_secs(90)).build();
    let mut budget=crate::execution_policy::StreamBudget::new(c.limits.max_transfer_bytes_per_sec)?;
    let mut lists=serde_json::Map::new();let mut total=0usize;
    let mut pace=crate::execution_policy::RequestPacer::new(c.max_api_requests_per_sec)?;
    for r in &c.resources{
        let (prefix,_,_)=resource(r).ok_or("Forbidden resource")?;
        let mut continuation=String::new();
        let mut tokens=HashSet::new();
        let mut names=HashSet::new();
        let mut merged:Option<Value>=None;
        let mut resource_version=None::<String>;
        let mut resource_bytes=0usize;
        for page in 0..c.max_pages_per_resource{
            c.limits.check_host()?;
            let mut u=Url::parse(&c.endpoint)?;
            u.set_path(&format!("/{prefix}/namespaces/{}/{r}",c.namespace));
            u.query_pairs_mut().append_pair("limit",&c.page_size.to_string());
            if !continuation.is_empty(){u.query_pairs_mut().append_pair("continue",&continuation);}
            pace.wait();
            let response=client.get(u.as_str()).set("Authorization",&auth).set("Accept","application/json")
                .call().map_err(|_|"Cluster resource GET rejected, TLS untrusted or API unavailable")?;
            if response.status()!=200{return Err("Unexpected cluster API status".into());}
            let mut input=response.into_reader();let mut raw=Zeroizing::new(Vec::new());
            let mut buf=[0u8;65536];
            loop{
                let n=budget.read(&mut input,&mut buf)?;
                if n==0{break;}
                if resource_bytes+n>MAX_RESPONSE||total+n>MAX_TOTAL{return Err("Cluster manifest export exceeds bounded size".into());}
                raw.extend_from_slice(&buf[..n]);total+=n;resource_bytes+=n;
            }
            let mut list=validate_list(&raw,&c.namespace,r)?;
            let version=list["metadata"]["resourceVersion"].as_str().ok_or("Missing resourceVersion")?;
            if resource_version.as_deref().is_some_and(|previous|previous!=version){
                return Err("Cluster pagination resourceVersion changed; retry whole backup".into());
            }
            resource_version=Some(version.to_string());
            continuation=list["metadata"]["continue"].as_str().unwrap_or("").to_string();
            let items=list["items"].as_array_mut().ok_or("Missing resource items")?;
            if items.len()>usize::from(c.page_size){return Err("API exceeded requested page size".into());}
            for item in items.iter(){
                let name=item["metadata"]["name"].as_str().filter(|s|!s.is_empty()).ok_or("Resource missing name")?;
                if !names.insert(name.to_string())||names.len()>MAX_ITEMS{return Err("Duplicate resource or item limit exceeded".into());}
            }
            if let Some(first)=merged.as_mut(){
                first["items"].as_array_mut().ok_or("Missing merged items")?.append(items);
            }else{
                merged=Some(list);
            }
            if continuation.is_empty(){break;}
            if !tokens.insert(continuation.clone())||page+1==c.max_pages_per_resource{
                return Err("Repeated continuation token or page ceiling reached; no backup published".into());
            }
        }
        let mut list=merged.ok_or("Empty API page sequence")?;
        let meta=list["metadata"].as_object_mut().ok_or("Invalid list metadata")?;
        meta.remove("continue");meta.remove("remainingItemCount");
        lists.insert(r.clone(),list);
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
        assert!(validate_list(&serde_json::to_vec(&incomplete).unwrap(),"demo","virtualmachines").is_ok());
        incomplete["metadata"]["continue"]=json!(123);
        assert!(validate_list(&serde_json::to_vec(&incomplete).unwrap(),"demo","virtualmachines").is_err());
    }
}
