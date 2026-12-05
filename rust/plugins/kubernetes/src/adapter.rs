//! No provider-specific implementation is called from the static core.
use serde_json::Value;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
#[path="../../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
mod linux{
 use super::*;
 use crate::{resources,adapter::common as c};
 use multi_backup_core::protected_config;
 use serde::Deserialize;
 use serde_json::json;
 use std::path::{Path,PathBuf};
 use zeroize::Zeroizing;
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct Profile{provider:String,access:String,config:PathBuf}
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct Import{profile:PathBuf,root:PathBuf,identity:PathBuf,label:String}
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct Restore{profile:PathBuf,root:PathBuf,identity:PathBuf,id:String,confirm:String}
 fn secret(p:&Path)->Result<()>{c::parent(p)?;let _raw=Zeroizing::new(protected_config::read_owner_only(p,65536)?);Ok(())}
 fn paths(root:&Path,inputs:&[&Path])->Result<()>{
  c::private_dir(root)?;
  for (i,p) in inputs.iter().enumerate(){
   if p.starts_with(root)||root.starts_with(p)||inputs[..i].contains(p){return Err("Distinct private cluster inputs outside store required".into());}
   secret(p)?;
  }Ok(())
 }
 fn profile(p:&Path,access:&str)->Result<PathBuf>{
  let v:Profile=c::profile(p)?;
  if v.provider!="kubernetes"||v.access!=access||v.config==p{return Err("Explicit role-specific Kubernetes profile required".into());}
  c::parent(&v.config)?;Ok(v.config)
 }
 pub fn run(role:u32,body:&[u8])->Result<Value>{
  match role{
   1=>{
    let r:Import=serde_json::from_slice(body)?;
    let p=profile(&r.profile,"backup-read")?;
    let cfg=resources::Config::load(&p)?;
    paths(&r.root,&[&r.profile,&p,&cfg.token_file,&r.identity])?;
    let b=resources::backup(&cfg,&r.root,&r.identity,&r.label)?;
    Ok(json!({"plugin":"kubernetes","direction":"b-in","id":b.id,"encrypted":true,"verified":true,
       "services_only":cfg.resources==vec!["services".to_owned()],"resources":cfg.resources,
       "secrets_read":false,"pvc_data_included":false,"vm_disks_included":false}))
   }
   4=>{
    let r:Restore=serde_json::from_slice(body)?;
    if r.id.len()!=64||!r.id.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){return Err("Exact snapshot ID required".into());}
    let p=profile(&r.profile,"restore-write")?;let cfg=resources::RestoreConfig::load(&p)?;
    paths(&r.root,&[&r.profile,&p,&cfg.token_file,&r.identity])?;
    let b=resources::restore_services_scoped(&cfg,&r.root,&r.identity,&r.id,&r.confirm)?;
    Ok(json!({"plugin":"kubernetes","direction":"r-out","create_only":b["create_only"],
      "independent_readback":b["independent_readback"],"services_created":b["services_created"].as_array().map(|a|a.len()),
      "workloads_started":false,"pvc_data_restored":false,"verified":true}))
   }
   _=>Err("Unknown Kubernetes role".into())
  }
 }
}
pub fn execute(id:&str,role:u32,body:&[u8])->Result<Value>{
 if id!="kubernetes"{return Err("Wrong provider".into());}
 #[cfg(target_os="linux")]{linux::run(role,body)}
 #[cfg(not(target_os="linux"))]{let _=(role,body);Err("Signed Kubernetes task requires Linux".into())}
}
