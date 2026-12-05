//! Bounded namespaced manifest backup and create-only internal Service recovery.
//! No Secret API or workload execution.
use multi_backup_core::{chunk_store::{BackupKind,LogicalBackup,Store},execution_policy::ExecutionLimits};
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
        let bytes=Zeroizing::new(multi_backup_core::protected_config::read_owner_only(p,32768)?);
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
    let secret=Zeroizing::new(multi_backup_core::protected_config::read_owner_only(&c.token_file,16384)?);
    let token=std::str::from_utf8(&secret)?.trim();
    if token.is_empty()||!token.bytes().all(|b|b.is_ascii_graphic()){return Err("Invalid API token".into());}
    let auth=Zeroizing::new(format!("Bearer {token}"));
    let client=multi_backup_core::http_tls::agent_builder().redirects(0).timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30)).timeout(Duration::from_secs(90)).build();
    let mut budget=multi_backup_core::execution_policy::StreamBudget::new(c.limits.max_transfer_bytes_per_sec)?;
    let mut lists=serde_json::Map::new();let mut total=0usize;
    let mut pace=multi_backup_core::execution_policy::RequestPacer::new(c.max_api_requests_per_sec)?;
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestoreConfig{
    pub endpoint:String,pub namespace:String,pub token_file:std::path::PathBuf,
    #[serde(default)]pub limits:ExecutionLimits,
    #[serde(default)]pub max_api_requests_per_sec:Option<u16>,
}
impl RestoreConfig{
    pub fn load(path:&Path)->Result<Self>{
        let raw=Zeroizing::new(multi_backup_core::protected_config::read_owner_only(path,32768)?);
        let c:Self=serde_json::from_slice(&raw)?;c.validate()?;Ok(c)
    }
    fn validate(&self)->Result<()>{
        Config{endpoint:self.endpoint.clone(),namespace:self.namespace.clone(),token_file:self.token_file.clone(),
            resources:vec!["services".into()],limits:self.limits.clone(),page_size:100,max_pages_per_resource:10,
            max_api_requests_per_sec:self.max_api_requests_per_sec}.validate()
    }
}
fn load_bundle(root:&Path,key:&Path,id:&str)->Result<(String,Value)>{
    // Immutable authenticated manifest ID and authenticated chunk reads.
    // The full bounded bundle is read before any remote mutation. A
    // concurrent purge may deny recovery, never substitute data or
    // publish a partial manifest. No private core lock/API dependency.
    let store=Store::open(root,key)?;
    if !store.verify(key,id)?.healthy{return Err("Cluster backup integrity failed".into());}
    let snap=store.load(key,id)?;
    let ns=snap.top_namespace.strip_prefix("cluster/").ok_or("Not a typed cluster backup")?;
    if !namespace(ns)||snap.kind!=BackupKind::Full||snap.parent_id.is_some()||snap.entries.len()!=1{
        return Err("Expected one standalone cluster manifest bundle".into());
    }
    let entry=&snap.entries[0];
    if entry.path!=format!("cluster/{ns}/resource-lists.json")&&entry.path!="resource-lists.json"{
        return Err("Unexpected cluster manifest archive member".into());
    }
    if entry.bytes==0||entry.bytes>MAX_TOTAL as u64{return Err("Cluster bundle exceeds bounded size".into());}
    let mut raw=Zeroizing::new(Vec::new());
    for chunk in &entry.chunks{
        let data=Zeroizing::new(store.read_chunk_ref(key,chunk)?);
        if raw.len()+data.len()>MAX_TOTAL{return Err("Cluster bundle exceeds bound".into());}
        raw.extend_from_slice(&data);
    }
    if raw.len() as u64!=entry.bytes{return Err("Manifest length mismatch".into());}
    let v:Value=serde_json::from_slice(&raw)?;
    if v["schema"]!=1||v["namespace"].as_str()!=Some(ns)||!v["resource_lists"].is_object(){
        return Err("Cluster bundle namespace/schema mismatch".into());
    }
    Ok((ns.into(),v))
}
fn service_for_restore(item:&Value,source:&str,dest:&str)->Result<Value>{
    let name=item["metadata"]["name"].as_str().ok_or("Missing service name")?;
    if !namespace(name)||item["metadata"]["namespace"].as_str()!=Some(source)||
       item["kind"].as_str().is_some_and(|x|x!="Service"){
        return Err("Invalid service identity".into());
    }
    let spec=item["spec"].as_object().ok_or("Invalid service spec")?;
    // Only ordinary internal ClusterIP Services. No workload execution,
    // external addresses, externalName, nodePort, load balancer or custom
    // annotations that could trigger controllers in the destination.
    if spec.get("type").and_then(Value::as_str).unwrap_or("ClusterIP")!="ClusterIP"||
       spec.get("clusterIP").and_then(Value::as_str)==Some("None")||
       ["externalIPs","externalName","loadBalancerIP","loadBalancerClass","healthCheckNodePort"].iter().any(|k|spec.get(*k).is_some_and(|v|!v.is_null()&&v.as_array().is_none_or(|a|!a.is_empty()))){
        return Err("Only ordinary internal ClusterIP services can be recreated".into());
    }
    let ports=spec.get("ports").and_then(Value::as_array).ok_or("Missing service ports")?;
    if ports.is_empty()||ports.len()>64{return Err("Invalid service port count".into());}
    let mut clean=Vec::new();
    for p in ports{
        let obj=p.as_object().ok_or("Invalid service port")?;
        if obj.contains_key("nodePort")||!obj.get("port").and_then(Value::as_u64).is_some_and(|x|(1..=65535).contains(&x)){
            return Err("Invalid service port or external nodePort".into());
        }
        let mut port=serde_json::Map::new();
        for field in ["name","port","protocol","targetPort","appProtocol"]{
            if let Some(v)=obj.get(field){port.insert(field.into(),v.clone());}
        }
        if !port.contains_key("protocol"){port.insert("protocol".into(),json!("TCP"));}
        if !port.contains_key("targetPort"){port.insert("targetPort".into(),obj["port"].clone());}
        clean.push(Value::Object(port));
    }
    let mut clean_spec=json!({"type":"ClusterIP","ports":clean});
    if let Some(selector)=spec.get("selector"){clean_spec["selector"]=selector.clone();}
    Ok(json!({"apiVersion":"v1","kind":"Service","metadata":{"name":name,"namespace":dest},"spec":clean_spec}))
}
/// Restore only internal services; no workloads, PVC contents, secrets,
/// owner references, status, custom annotations or external exposure.
pub fn restore_services_scoped(c:&RestoreConfig,root:&Path,key:&Path,id:&str,confirm:&str)->Result<Value>{
    // Signed restore always requires independent GET readback.
    let readback=true;
    c.validate()?;c.limits.check_host()?;
    let (source,bundle)=load_bundle(root,key,id)?;
    if source==c.namespace||confirm!=format!("NEW-SERVICES:{}:{}",source,c.namespace){
        return Err("Restore requires a different explicitly confirmed namespace".into());
    }
    let items=bundle["resource_lists"]["services"]["items"].as_array().ok_or("Backup contains no service list")?;
    if items.is_empty()||items.len()>MAX_ITEMS{return Err("Invalid service inventory".into());}
    let mut names=HashSet::new();let mut objects=Vec::new();
    for item in items{
        let obj=service_for_restore(item,&source,&c.namespace)?;
        if !names.insert(obj["metadata"]["name"].as_str().unwrap_or("").to_owned()){return Err("Duplicate service".into());}
        objects.push(obj);
    }
    let token=Zeroizing::new(multi_backup_core::protected_config::read_owner_only(&c.token_file,16384)?);
    let token=std::str::from_utf8(&token)?.trim();
    if token.is_empty()||!token.bytes().all(|b|b.is_ascii_graphic()){return Err("Invalid restore token".into());}
    let auth=Zeroizing::new(format!("Bearer {token}"));
    let client=multi_backup_core::http_tls::agent_builder().redirects(0).timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30)).timeout(Duration::from_secs(90)).build();
    let mut pace=multi_backup_core::execution_policy::RequestPacer::new(c.max_api_requests_per_sec)?;
    let mut base=Url::parse(&c.endpoint)?;
    base.set_path(&format!("/api/v1/namespaces/{}/services",c.namespace));
    let mut dry=base.clone();dry.query_pairs_mut().append_pair("dryRun","All");
    for o in &objects{
        c.limits.check_host()?;pace.wait();
        let response=client.post(dry.as_str()).set("Authorization",&auth).set("Content-Type","application/json")
            .send_json(o.clone()).map_err(|_|"Cluster create-only dry run refused; no service created")?;
        if response.status()!=201{return Err("Unexpected dry-run create status".into());}
    }
    let mut created=Vec::new();
    for o in &objects{
        c.limits.check_host()?;pace.wait();
        let response=client.post(base.as_str()).set("Authorization",&auth).set("Content-Type","application/json")
            .send_json(o.clone()).map_err(|_|"Cluster service creation refused; inspect any partial new objects; no automatic deletion")?;
        if response.status()!=201{return Err("Unexpected service create status".into());}
        let mut raw=Vec::new();response.into_reader().take(MAX_RESPONSE as u64+1).read_to_end(&mut raw)?;
        if raw.len()>MAX_RESPONSE{return Err("Oversized create result".into());}
        let v:Value=serde_json::from_slice(&raw)?;
        if v["metadata"]["namespace"]!=c.namespace||v["metadata"]["name"]!=o["metadata"]["name"]||
            v["metadata"]["uid"].as_str().filter(|x|!x.is_empty()).is_none()||
            service_for_restore(&v,&c.namespace,&c.namespace)?["spec"]!=o["spec"]{
            return Err("Created service response differs from sanitized intent; inspect manually".into());
        }
        if readback{
            let name=v["metadata"]["name"].as_str().ok_or("Missing created Service name")?;
            let mut u=base.clone();u.path_segments_mut().map_err(|_|"Invalid Service URL")?.push(name);
            pace.wait();
            let response=client.get(u.as_str()).set("Authorization",&auth).set("Accept","application/json")
                .call().map_err(|_|"Independent Service readback refused; inspect new Service")?;
            if response.status()!=200{return Err("Unexpected Service readback status".into());}
            let mut raw=Zeroizing::new(Vec::new());
            response.into_reader().take(MAX_RESPONSE as u64+1).read_to_end(&mut *raw)?;
            if raw.len()>MAX_RESPONSE{return Err("Oversized Service readback".into());}
            let after:Value=serde_json::from_slice(&raw)?;
            if after["metadata"]["uid"]!=v["metadata"]["uid"]||after["metadata"]["name"]!=v["metadata"]["name"]||
                after["metadata"]["namespace"]!=c.namespace||
                service_for_restore(&after,&c.namespace,&c.namespace)?["spec"]!=o["spec"]{
                return Err("Independent Service readback differs".into());
            }
        }
        created.push(json!({"name":v["metadata"]["name"],"uid":v["metadata"]["uid"]}));
    }
    Ok(json!({"provider":"kubernetes","source_namespace":source,"destination_namespace":c.namespace,
        "services_created":created,"create_only":true,"independent_readback":readback,"workloads_started":false,"pvc_data_restored":false}))
}
#[cfg(test)]
mod service_restore_tests{
    use super::*;
    #[test]fn restore_requires_explicit_single_job_and_thread(){
        let mut v=json!({"endpoint":"https://kube.example.org","namespace":"new","token_file":"/private/token"});
        let c:RestoreConfig=serde_json::from_value(v.clone()).unwrap();
        assert!(c.validate().is_err());
        v["limits"]=json!({"max_concurrent_jobs":1,"threads_per_job":1});
        let c:RestoreConfig=serde_json::from_value(v.clone()).unwrap();
        assert!(c.validate().is_ok());
        v["limits"]["threads_per_job"]=json!(2);
        let c:RestoreConfig=serde_json::from_value(v).unwrap();
        assert!(c.validate().is_err());
    }
    #[test]fn sanitize_and_reject_external_service(){
        let mut v=json!({"kind":"Service","metadata":{"name":"internal","namespace":"source","uid":"old","annotations":{"danger":"ignored"}},
            "spec":{"type":"ClusterIP","clusterIP":"10.0.0.1","selector":{"app":"demo"},"ports":[{"port":80,"targetPort":8080}]}});
        let clean=service_for_restore(&v,"source","new").unwrap();
        assert_eq!(clean["metadata"],json!({"name":"internal","namespace":"new"}));
        assert!(clean["spec"].get("clusterIP").is_none());
        v["spec"]["type"]=json!("LoadBalancer");assert!(service_for_restore(&v,"source","new").is_err());
        v["spec"]["type"]=json!("ClusterIP");v["spec"]["ports"][0]["nodePort"]=json!(30001);
        assert!(service_for_restore(&v,"source","new").is_err());
    }
}
