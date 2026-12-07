//! Explicit local signed PVE vzdump launch. A UPID is not archive evidence.
//! No automatic retry: an ambiguous POST may already have started vzdump.
use multi_backup_core::{virtualization_inventory::{Config,inventory},http_tls};
use serde::Deserialize;
use serde_json::{Value,json};
use std::{io::Read,path::PathBuf,time::Duration};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
fn default_timeout()->u64{60}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Request{operation:String,profile:PathBuf,node:String,kind:String,vmid:u32,mode:String,storage:String,confirm:String,
 #[serde(default="default_timeout")]operation_timeout_seconds:u64}
fn component(s:&str)->bool{!s.is_empty()&&s.len()<=64&&s.as_bytes()[0].is_ascii_alphanumeric()&&
 s.bytes().all(|b|b.is_ascii_alphanumeric()||b"_.-".contains(&b))}
fn validate(r:&Request)->Result<()>{
 multi_backup_core::operation_timeout::validate(r.operation_timeout_seconds)?;
 if r.operation!="vzdump-start-v1"||!component(&r.node)||!component(&r.storage)||
 !matches!(r.kind.as_str(),"qemu"|"lxc")||!matches!(r.mode.as_str(),"snapshot"|"suspend"|"stop")||
 !(100..=999_999_999).contains(&r.vmid)||
 r.confirm!=format!("{}:{}:{}:{}",r.kind,r.vmid,r.mode,r.storage){
  return Err("Exact single-guest vzdump launch confirmation required".into());
 }
 Ok(())
}
pub(crate) fn execute(body:&[u8])->Result<Value>{
 let r:Request=serde_json::from_slice(body)?;validate(&r)?;
 let cfg=Config::load(&r.profile)?;
 if cfg.provider!="proxmox"{return Err("PVE control endpoint required".into());}
 let inv=inventory(&cfg)?;
 if inv.items.iter().filter(|v|v.id==r.vmid.to_string()&&v.kind==r.kind&&v.node.as_deref()==Some(r.node.as_str())).count()!=1{
  return Err("Exact guest/kind/node not confirmed by provider inventory".into());
 }
 let endpoint=format!("{}/api2/json/nodes/{}/vzdump",cfg.endpoint.trim_end_matches('/'),r.node);
 // All variable form components are validated ASCII URL-unreserved values.
 let form=format!("vmid={}&mode={}&storage={}&compress=zstd&remove=0",r.vmid,r.mode,r.storage);
 let timeout=Duration::from_secs(r.operation_timeout_seconds);
 let client=http_tls::agent_builder().redirects(0).timeout_connect(timeout.min(Duration::from_secs(10)))
  .timeout_read(timeout).timeout_write(timeout).timeout(timeout).build();
 let authorization=Zeroizing::new(format!("PVEAPIToken={}={}",cfg.token_id,cfg.token_secret));
 let response=client.post(&endpoint).set("Authorization",&authorization)
  .set("Content-Type","application/x-www-form-urlencoded").send_string(&form)
  .map_err(|_|"PVE launch failed or uncertain; inspect provider tasks before retry")?;
 if response.status()!=200{return Err("Unexpected PVE launch status; inspect provider tasks".into());}
 let mut bytes=Vec::new();response.into_reader().take(8193).read_to_end(&mut bytes)?;
 if bytes.len()>8192{return Err("Oversized PVE launch response; inspect provider tasks".into());}
 let v:Value=serde_json::from_slice(&bytes)?;
 let upid=v["data"].as_str().filter(|u|u.len()>=20&&u.len()<=512&&u.starts_with(&format!("UPID:{}:",r.node))&&
 u.bytes().all(|b|b.is_ascii_alphanumeric()||b":._-@!".contains(&b))).ok_or("Missing or invalid PVE task receipt; inspect provider tasks")?;
 Ok(json!({"plugin":"proxmox","direction":"b-in","operation":"vzdump-start-v1",
 "task_accepted":true,"archive_verified":false,"receipt":{"provider":"proxmox","guest_kind":r.kind,
 "guest_id":r.vmid,"node":r.node,"mode":r.mode,"storage":r.storage,"upid":upid,
 "task_accepted":true,"archive_verified":false,"restore_certified":false}}))
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn rejects_bad_confirmation_and_cross_target_before_provider_io(){
  let mut v=json!({"operation":"vzdump-start-v1","profile":"/missing/config","node":"node1","kind":"qemu","vmid":101,"mode":"snapshot","storage":"pbs","confirm":"wrong"});
  assert!(execute(&serde_json::to_vec(&v).unwrap()).unwrap_err().to_string().contains("confirmation"));
  v["confirm"]=json!("qemu:101:snapshot:pbs");assert!(validate(&serde_json::from_value(v.clone()).unwrap()).is_ok());
  v["node"]=json!("node/../other");assert!(validate(&serde_json::from_value(v.clone()).unwrap()).is_err());
  v["node"]=json!("node1");v["operation_timeout_seconds"]=json!(0);assert!(validate(&serde_json::from_value(v).unwrap()).is_err());
 }
}
