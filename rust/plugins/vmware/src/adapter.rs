//! Signed-only VMware offline package/VM transfer; no legacy dispatch.
use serde_json::Value;
type Res<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
#[path="../../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
mod linux{
 use super::{Res,Value,common as c};
 use crate::ovf;
 use multi_backup_core::protected_config;
 use serde::Deserialize;
 use std::path::{Path,PathBuf};
 use zeroize::Zeroizing;
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct Import{profile:PathBuf,root:PathBuf,identity:PathBuf,label:String,stage_root:PathBuf}
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct Package{operation:String,root:PathBuf,identity:PathBuf,label:String,stage_root:PathBuf,source:PathBuf,source_moref:String,expected_fingerprint:String}
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct Restore{profile:PathBuf,root:PathBuf,identity:PathBuf,id:String,stage_root:PathBuf,new_name:String,confirm:String}
 fn distinct(a:&Path,b:&Path)->bool{!a.starts_with(b)&&!b.starts_with(a)}
 fn scope(root:&Path,key:&Path,stage:&Path,profile:Option<&Path>)->Res<()>{
  c::private_dir(root)?;c::private_dir(stage)?;c::parent(key)?;
  if !distinct(root,key)||!distinct(stage,root)||!distinct(stage,key){return Err("Separate encrypted store, protected staging and age identity required".into());}
  let _key=Zeroizing::new(protected_config::read_owner_only(key,65536)?);
  if let Some(p)=profile{c::parent(p)?;if p==key||!distinct(root,p)||!distinct(stage,p){return Err("Separate VMware profile required".into());}}
  Ok(())
 }
 fn hash(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
 fn receipt(b:ovf::Receipt,direction:&str)->Res<Value>{
  let mut v=serde_json::to_value(b)?;
  v["plugin"]=Value::String("vmware".into());v["direction"]=Value::String(direction.into());
  if direction=="r-out"{v["create_only"]=v["imported_new_vm"].clone();}
  else{v["verified"]=Value::Bool(true);}
  Ok(v)
 }
 pub fn run(role:u32,body:&[u8])->Res<Value>{
  match role{
   1=>{
    let v:Value=serde_json::from_slice(body)?;
    match v.get("operation"){
     None=>{
      let r:Import=serde_json::from_slice(body)?;scope(&r.root,&r.identity,&r.stage_root,Some(&r.profile))?;
      let p=ovf::Profile::load(&r.profile)?;
      receipt(ovf::backup(&p,&r.root,&r.identity,&r.label,&r.stage_root)?,"b-in")
     }
     Some(Value::String(s)) if s=="offline-package-v1"=>{
      let r:Package=serde_json::from_slice(body)?;
      if r.operation!="offline-package-v1"||!hash(&r.expected_fingerprint){return Err("Exact package fingerprint required".into());}
      scope(&r.root,&r.identity,&r.stage_root,None)?;
      c::private_dir(&r.source)?;
      if r.source==r.stage_root||!r.source.starts_with(&r.stage_root){return Err("Private package under staging required".into());}
      receipt(ovf::backup_package(&r.root,&r.identity,&r.stage_root,&r.source,&r.source_moref,&r.expected_fingerprint,&r.label)?,"b-in")
     }
     _=>Err("Unknown VMware backup operation".into())
    }
   }
   4=>{
    let r:Restore=serde_json::from_slice(body)?;scope(&r.root,&r.identity,&r.stage_root,Some(&r.profile))?;
    if !hash(&r.id){return Err("Exact backup ID required".into());}
    let p=ovf::Profile::load(&r.profile)?;
    receipt(ovf::restore_new(&p,&r.root,&r.identity,&r.id,&r.stage_root,&r.new_name,&r.confirm)?,"r-out")
   }
   _=>Err("Unknown VMware role".into())
  }
 }
}
pub fn execute(id:&str,role:u32,body:&[u8])->Res<Value>{
 if id!="vmware"{return Err("Wrong module identity".into());}
 #[cfg(target_os="linux")]{linux::run(role,body)}
 #[cfg(not(target_os="linux"))]{let _=(role,body);Err("Signed VMware tasks require Linux".into())}
}
