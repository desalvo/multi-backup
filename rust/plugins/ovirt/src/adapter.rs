//! Signed-only oVirt disk transfer and offline recovery. No fallback.
use serde_json::Value;
type Res<T>=Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[cfg(target_os="linux")]
#[path="../../database-snapshot-common/linux.rs"]mod common;
#[cfg(target_os="linux")]
mod linux{
 use super::{Res,Value,common as c};
 use crate::imageio;
 use multi_backup_core::{chunk_store::{Store,BackupKind},protected_config};
 use serde::Deserialize;
 use serde_json::json;
 use std::{ffi::CString,fs::{self,File,OpenOptions},os::{fd::AsRawFd,unix::fs::OpenOptionsExt},path::{Path,PathBuf}};
 use zeroize::Zeroizing;
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct Import{profile:PathBuf,root:PathBuf,identity:PathBuf,label:String}
 #[derive(Deserialize)]#[serde(deny_unknown_fields)]
 struct Recover{root:PathBuf,identity:PathBuf,id:String,destination:PathBuf,confirm:String}
 fn hash(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
 fn uuid(s:&str)->bool{s.len()==36&&s.bytes().enumerate().all(|(i,b)|if [8,13,18,23].contains(&i){b==b'-'}else{b.is_ascii_digit()||matches!(b,b'a'..=b'f')})}
 fn distinct(a:&Path,b:&Path)->bool{!a.starts_with(b)&&!b.starts_with(a)}
 fn scope(root:&Path,key:&Path)->Res<()>{
  c::private_dir(root)?;c::parent(key)?;
  if !distinct(root,key){return Err("Separate encrypted store and age identity required".into());}
  let _key=Zeroizing::new(protected_config::read_owner_only(key,65536)?);Ok(())
 }
 pub fn run(role:u32,body:&[u8])->Res<Value>{
  match role{
   1=>{
    let r:Import=serde_json::from_slice(body)?;
    scope(&r.root,&r.identity)?;c::parent(&r.profile)?;
    if r.profile==r.identity||!distinct(&r.root,&r.profile){return Err("Separate oVirt read profile required".into());}
    let cfg=imageio::Config::load(&r.profile)?;
    let b=imageio::backup(&cfg,&r.root,&r.identity,&r.label)?;
    Ok(json!({"plugin":"ovirt","direction":"b-in","id":b.id,"encrypted":true,"verified":true}))
   }
   4=>{
    let r:Recover=serde_json::from_slice(body)?;
    scope(&r.root,&r.identity)?;
    let parent=c::parent(&r.destination)?;c::absent(&r.destination)?;
    if !hash(&r.id)||!distinct(&r.root,&r.destination)||!distinct(&r.identity,&r.destination)||
       ["/dev","/proc","/sys","/etc","/boot","/usr","/run"].iter().any(|d|r.destination.starts_with(d))||
       r.confirm!=format!("NEW-VIRTUAL-RECOVERY:ovirt:{}",r.destination.display()){
      return Err("Exact new ordinary offline oVirt recovery required".into());
    }
    let store=Store::open(&r.root,&r.identity)?;
    if !store.verify(&r.identity,&r.id)?.healthy{return Err("Invalid encrypted oVirt backup".into());}
    let b=store.load(&r.identity,&r.id)?;
    if b.kind!=BackupKind::Full||b.parent_id.is_some()||!b.top_namespace.is_empty()||b.entries.len()!=1{return Err("Expected standalone oVirt disk".into());}
    let e=&b.entries[0];let parts:Vec<_>=e.path.split('/').collect();
    if parts.len()!=6||parts[0]!="ovirt"||parts[1]!="vm"||!uuid(parts[2])||parts[3]!="backup"||!uuid(parts[4])||
       !parts[5].rsplit_once('.').is_some_and(|(disk,ext)|uuid(disk)&&matches!(ext,"raw"|"qcow2"))||e.bytes==0{
       return Err("Wrong provider disk manifest".into());
    }
    let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW).open(parent)?;
    let pinned=PathBuf::from(format!("/proc/self/fd/{}",dir.as_raw_fd()));
    let stage=tempfile::Builder::new().prefix(".mb-ovirt-").tempdir_in(&pinned)?;
    let target=stage.path().join("tree");
    if store.restore(&r.identity,&r.id,None,&target)?!=1{return Err("Incomplete offline oVirt restore".into());}
    let recovered=target.join(&e.path);
    if !fs::symlink_metadata(&recovered)?.is_file()||fs::metadata(&recovered)?.len()!=e.bytes{return Err("Restored disk length differs".into());}
    File::open(&recovered)?.sync_all()?;
    let staging=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW).open(stage.path())?;
    let from=CString::new("tree")?;
    use std::os::unix::ffi::OsStrExt;
    let to=CString::new(r.destination.file_name().ok_or("Missing destination name")?.as_bytes())?;
    let rc=unsafe{libc::syscall(libc::SYS_renameat2,staging.as_raw_fd(),from.as_ptr(),dir.as_raw_fd(),to.as_ptr(),libc::RENAME_NOREPLACE)};
    if rc!=0{return Err("Exclusive oVirt publish failed; no overwrite fallback".into());}
    dir.sync_all()?;
    Ok(json!({"plugin":"ovirt","direction":"r-out","bytes":e.bytes,"verified":true,"create_only":true,"offline_only":true,"guest_boot_certified":false}))
   }
   _=>Err("Unknown signed oVirt role".into())
  }
 }
}
pub fn execute(id:&str,role:u32,body:&[u8])->Res<Value>{
 if id!="ovirt"{return Err("Fixed oVirt module identity required".into());}
 #[cfg(target_os="linux")]{linux::run(role,body)}
 #[cfg(not(target_os="linux"))]{let _=(role,body);Err("Signed oVirt requires Linux".into())}
}
