//! Independent signed tree tasks for legacy mounted filesystem providers.
//! Uses the shared encrypted chunk store, not the static provider dispatcher.
//! Operator-attested stable read-only source; no mount orchestration, ACL,
//! ownership or full filesystem metadata fidelity claim. Linux only.
use serde_json::Value;
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
pub fn dispatch(provider:&str,types:&[&str],role:u32,body:&[u8],
 exact:fn(&str,&[&str],u32,&[u8])->Res<Value>)->Res<Value>{
 let v:Value=serde_json::from_slice(body)?;
 match v.get("operation"){
  None=>exact(provider,types,role,body),
  Some(Value::String(s)) if s=="tree-backup-v1"||s=="tree-restore-v1"=>{
   #[cfg(target_os="linux")]{linux::run(provider,types,role,body)}
   #[cfg(not(target_os="linux"))]{let _=(provider,types,role,body);Err("Linux tree worker required".into())}
  }
  _=>Err("Unknown signed mounted operation".into()),
 }
}
#[cfg(target_os="linux")]
#[path="../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
mod linux{
 use super::{Res,Value,common as c};
 use multi_backup_core::{chunk_store::{Store,Source,BackupKind},protected_config,backup_policy};
 use serde::Deserialize;
 use serde_json::json;
 use std::{ffi::CString,fs::{self,File,OpenOptions},os::{fd::AsRawFd,unix::fs::{MetadataExt,OpenOptionsExt}},path::{Path,PathBuf},process::Command};
 use zeroize::Zeroizing;
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct Profile{provider:String,mount:PathBuf,source:String,fs_type:String,mount_id:u64,access:String,snapshot_attested:bool}
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct Backup{operation:String,profile:PathBuf,root:PathBuf,identity:PathBuf,storage_id:String,label:String,namespace:String,
  #[serde(default)]top_namespace:String,#[serde(default)]parent_id:Option<String>}
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct Restore{operation:String,profile:PathBuf,root:PathBuf,identity:PathBuf,storage_id:String,backup_id:String,filename:String,confirm:String,
  #[serde(default)]selections:Vec<String>}
 fn hash(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
 fn name(s:&str)->bool{!s.is_empty()&&s.len()<=150&&s.starts_with("restored-")&&!s.contains("..")&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
 fn descriptor_id(f:&File)->Res<u64>{
  let info=fs::read_to_string(format!("/proc/self/fdinfo/{}",f.as_raw_fd()))?;
  Ok(info.lines().find_map(|s|s.strip_prefix("mnt_id:")).ok_or("Missing mount descriptor ID")?.trim().parse()?)
 }
 fn directory(p:&Path)->Res<File>{Ok(OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW).open(p)?)}
 fn profile(provider:&str,types:&[&str],path:&Path,write:bool)->Res<Profile>{
  let p:Profile=c::profile(path)?;
  if p.provider!=provider||!types.contains(&p.fs_type.as_str())||p.mount_id==0||
   p.source.is_empty()||p.source.len()>1024||p.source.chars().any(char::is_control)||
   p.access!=if write{"restore-write"}else{"backup-read"}||
   (!write&&!p.snapshot_attested)||!c::safe_path(&p.mount)||p.mount.canonicalize()?!=p.mount||
   ["/dev","/proc","/sys","/etc","/boot","/usr","/run"].iter().any(|d|p.mount.starts_with(d)){
   return Err("Exact mounted tree profile required".into());
  }Ok(p)
 }
 struct Mount{p:Profile,dir:File,dev:u64,ino:u64,write:bool}
 impl Mount{
  fn open(p:Profile,write:bool)->Res<Self>{
   let dir=directory(&p.mount)?;let m=dir.metadata()?;
   let v=Self{p,dir,dev:m.dev(),ino:m.ino(),write};v.recheck()?;Ok(v)
  }
  fn recheck(&self)->Res<()>{
   let p=&self.p;let current=directory(&p.mount)?;let m=current.metadata()?;
   if descriptor_id(&self.dir)?!=p.mount_id||descriptor_id(&current)?!=p.mount_id||m.dev()!=self.dev||m.ino()!=self.ino{return Err("Pinned mount changed".into());}
   let mut cmd=Command::new("/usr/bin/findmnt");
   cmd.env_clear().env("PATH","/usr/bin:/bin").args(["--json","--mountpoint"]).arg(&p.mount).args(["--output","ID,TARGET,SOURCE,FSTYPE,OPTIONS"]);
   let v:Value=serde_json::from_slice(&c::run(cmd)?)?;
   let rows=v["filesystems"].as_array().filter(|a|a.len()==1).ok_or("Ambiguous mount")?;let r=&rows[0];
   let id=r["id"].as_u64().or_else(||r["id"].as_str().and_then(|x|x.parse().ok()));
   if id!=Some(p.mount_id)||r["target"].as_str()!=p.mount.to_str()||r["source"].as_str()!=Some(p.source.as_str())||
      r["fstype"].as_str()!=Some(p.fs_type.as_str())||!r["options"].as_str().is_some_and(|o|o.split(',').any(|v|v==if self.write{"rw"}else{"ro"})){
      return Err("Exact mount source/type/access differs".into());
   }
   // Reject nested mounts; tree traversal must not silently cross to a
   // different filesystem. Recheck before publication as well.
   let raw=fs::read_to_string("/proc/self/mountinfo")?;
   if raw.len()>16*1024*1024{return Err("Mount inventory too large".into());}
   let root=p.mount.to_str().ok_or("UTF-8 mount required")?;
   for line in raw.lines(){
    let Some((left,_))=line.split_once(" - ")else{return Err("Malformed mountinfo".into());};
    let mp=left.split_whitespace().nth(4).ok_or("Malformed mount path")?;
    let decoded=mp.replace("\\040"," ").replace("\\011","\t").replace("\\012","\n").replace("\\134","\\");
    if decoded!=root&&Path::new(&decoded).starts_with(&p.mount){return Err("Nested mount is not permitted in tree tasks".into());}
   }Ok(())
  }
  fn separate(&self,path:&Path,dir:bool)->Res<()>{
   let parent=if dir{c::private_dir(path)?;path}else{c::parent(path)?};
   if parent.starts_with(&self.p.mount)||self.p.mount.starts_with(parent){return Err("Store or credential overlaps mount".into());}
   let d=directory(parent)?;
   if descriptor_id(&d)?==self.p.mount_id||d.metadata()?.dev()==self.dev{return Err("Store or credential aliases source filesystem".into());}Ok(())
  }
  fn store(&self,profile:&Path,root:&Path,identity:&Path,id:&str)->Res<(Store,Zeroizing<Vec<u8>>)>{
   if !hash(id)||profile==identity||identity.starts_with(root)||profile.starts_with(root){return Err("Separate pinned store and credentials required".into());}
   self.separate(profile,false)?;self.separate(root,true)?;self.separate(identity,false)?;
   let key=Zeroizing::new(protected_config::read_owner_only(identity,65536)?);
   let store=Store::open(root,identity)?;
   if store.storage_id()!=id{return Err("Authenticated store identity differs".into());}
   Ok((store,key))
  }
 }
 pub fn run(provider:&str,types:&[&str],role:u32,body:&[u8])->Res<Value>{
  match role{
   1=>{
    let r:Backup=serde_json::from_slice(body)?;
    if r.operation!="tree-backup-v1"||r.label.trim().is_empty()||r.label.len()>256||!backup_policy::safe_namespace(&r.namespace)||
     (!r.top_namespace.is_empty()&&!backup_policy::safe_namespace(&r.top_namespace))||r.parent_id.as_ref().is_some_and(|s|!hash(s)){
     return Err("Invalid signed tree backup request".into());
    }
    let mount=Mount::open(profile(provider,types,&r.profile,false)?,false)?;
    let (store,_key)=mount.store(&r.profile,&r.root,&r.identity,&r.storage_id)?;
    let kind=if r.parent_id.is_some(){BackupKind::Incremental}else{BackupKind::Full};
    let snapshot=store.backup_in_namespace_mode_guard_filtered_limited(&r.identity,&r.label,&r.top_namespace,
       &[Source{namespace:r.namespace,directory:mount.p.mount.clone()}],kind,r.parent_id.as_deref(),false,
       &|_|mount.recheck().map_err(|_|"Pinned mounted tree changed".to_owned()),None)?;
    if !store.verify(&r.identity,&snapshot.id)?.healthy{return Err("Encrypted tree verification failed".into());}
    mount.recheck()?;
    Ok(json!({"plugin":provider,"direction":"b-in","operation":"tree-backup-v1","id":snapshot.id,"storage_id":r.storage_id,"verified":true}))
   }
   4=>{
    let r:Restore=serde_json::from_slice(body)?;
    if r.operation!="tree-restore-v1"||!hash(&r.backup_id)||!name(&r.filename)||r.selections.len()>1000{return Err("Invalid exact tree restore".into());}
    let mount=Mount::open(profile(provider,types,&r.profile,true)?,true)?;
    if r.confirm!=format!("NEW-TREE:{}:{}:{}:{}",provider,mount.p.mount_id,r.backup_id,r.filename){return Err("Exact new tree target confirmation required".into());}
    let (store,_key)=mount.store(&r.profile,&r.root,&r.identity,&r.storage_id)?;
    if !store.verify(&r.identity,&r.backup_id)?.healthy{return Err("Encrypted tree integrity failed".into());}
    let root=PathBuf::from(format!("/proc/self/fd/{}",mount.dir.as_raw_fd()));
    let final_path=root.join(&r.filename);c::absent(&final_path)?;
    // Restore into a private directory on the pinned mount, then publish
    // using RENAME_NOREPLACE. Unsupported filesystems fail closed; never
    // fall back to ordinary rename which can replace an empty directory.
    let stage=tempfile::Builder::new().prefix(".mb-tree-").tempdir_in(&root)?;
    let staged=stage.path().join("tree");
    let count=store.restore_many_limited(&r.identity,&r.backup_id,&r.selections,&staged,None)?;
    let stage_fd=directory(stage.path())?;
    if descriptor_id(&stage_fd)?!=mount.p.mount_id{return Err("Restore staging mount changed".into());}
    mount.recheck()?;
    let from=CString::new("tree")?;let to=CString::new(r.filename.as_str())?;
    let rc=unsafe{libc::syscall(libc::SYS_renameat2,stage_fd.as_raw_fd(),from.as_ptr(),mount.dir.as_raw_fd(),to.as_ptr(),libc::RENAME_NOREPLACE)};
    if rc!=0{return Err("Exclusive tree publish failed or unsupported; no overwrite fallback".into());}
    mount.dir.sync_all()?;mount.recheck()?;
    Ok(json!({"plugin":provider,"direction":"r-out","operation":"tree-restore-v1","id":r.backup_id,"restored_members":count,"create_only":true,"verified":true}))
   }
   _=>Err("Tree operation supports B-In or R-Out only".into())
  }
 }
}
#[cfg(test)]mod tests{
 use super::*;
 fn deny(_: &str,_:&[&str],_:u32,_:&[u8])->Res<Value>{Err("exact fallback".into())}
 #[test]fn unknown_and_wrong_role_never_fall_back(){
  assert!(dispatch("posix",&["ext4"],2,br#"{"operation":"tree-backup-v1"}"#,deny).is_err());
  assert!(dispatch("posix",&["ext4"],1,br#"{"operation":"unknown"}"#,deny).is_err());
  assert!(dispatch("posix",&["ext4"],1,b"{}",deny).is_err());
 }
}
