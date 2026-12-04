//! Bounded signed VHDX handoff; no VM orchestration or native service access.
//! Provider-specific 16 MiB cap because QEMU's minimal nonzero VHDX exceeds
//! 8 MiB. Other providers keep their exact previous source and limits.
use crate::{common as c,PROVIDER,EXTENSION,Res};
use multi_backup_core::{cloud_drive,https_object,protected_config};
use serde::Deserialize;
use std::{fs::{self,File,OpenOptions},io::{Cursor,Read,Write},os::unix::fs::{MetadataExt,OpenOptionsExt},
 path::{Path,PathBuf},process::{Command,Stdio}};
use zeroize::Zeroizing;
const MAX:u64=16*1024*1024;
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Source{source:PathBuf,ram_stage:PathBuf,bytes:u64,sha256:String,quiesced:bool}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Target{ram_stage:PathBuf,destination:PathBuf}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Backup{profile:PathBuf,recipient:String,destination:PathBuf}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Restore{profile:PathBuf,archive:PathBuf,identity:PathBuf,bytes:u64,sha256:String,confirm:String}
fn bound(n:u64)->Res<()>{if n==0||n>MAX{return Err("VHDX exceeds 16 MiB bound".into());}Ok(())}
fn suffix(p:&Path,s:&str)->bool{p.extension().and_then(|v|v.to_str())==Some(s)}
fn open_private(path:&Path,limit:u64)->Res<File>{
 c::parent(path)?;
 let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(path)?;
 let m=f.metadata()?;
 if !m.is_file()||m.uid()!=unsafe{libc::geteuid()}||m.mode()&0o077!=0||m.nlink()!=1||m.len()==0||m.len()>limit{
  return Err("Private bounded regular input required".into());
 }Ok(f)
}
pub(crate) fn validate(data:&[u8])->Res<()>{
 bound(data.len() as u64)?;
 if !data.starts_with(b"vhdxfile")||[65536usize,131072].iter().any(|&p|data.get(p..p+4)!=Some(b"head".as_slice()))||
 [196608usize,262144].iter().any(|&p|data.get(p..p+4)!=Some(b"regi".as_slice())){
  return Err("VHDX redundant signatures required".into());
 }Ok(())
}
fn backup(r:Backup)->Res<serde_json::Value>{
 let p:Source=c::profile(&r.profile)?;bound(p.bytes)?;
 if !p.quiesced||!suffix(&p.source,EXTENSION)||!suffix(&r.destination,"age"){return Err("Quiescent VHDX and new age destination required".into());}
 let sha=cloud_drive::backup_digest(&p.sha256)?;
 let proof=c::ram_proof(&p.ram_stage)?;c::parent(&r.destination)?;c::absent(&r.destination)?;
 let mut data=Zeroizing::new(Vec::new());
 https_object::pinned_copy(open_private(&p.source,MAX)?,&mut *data,p.bytes,&sha)?;
 validate(&data)?;
 if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
 let (cn,cd)=https_object::encrypt_reader(Cursor::new(data.as_slice()),p.bytes,&sha,&r.recipient,&r.destination)?;
 File::open(c::parent(&r.destination)?)?.sync_all()?;
 Ok(serde_json::json!({"plugin":PROVIDER,"direction":"b-in","bytes":p.bytes,"sha256":sha,"ciphertext_bytes":cn,"ciphertext_sha256":cd,"native_archive_import":true,"operator_quiescence_attested":true,"stage":"candidate"}))
}
fn restore(r:Restore)->Res<serde_json::Value>{
 bound(r.bytes)?;
 let p:Target=c::profile(&r.profile)?;
 if !suffix(&p.destination,EXTENSION)||!suffix(&r.archive,"age")||r.confirm!=format!("NEW-HYPERV-ARCHIVE:{}",p.destination.display())||
 r.identity==r.archive||r.identity==r.profile||r.identity==p.destination{return Err("Exact new VHDX destination and distinct key required".into());}
 let sha=cloud_drive::backup_digest(&r.sha256)?;
 let dir=c::parent(&p.destination)?;c::absent(&p.destination)?;
 let proof=c::ram_proof(&p.ram_stage)?;
 c::parent(&r.identity)?;
 let key=Zeroizing::new(protected_config::read_owner_only(&r.identity,65536)?);
 let stage=tempfile::Builder::new().prefix("mb-hyperv-").tempdir_in(&p.ram_stage)?;
 let keypath=stage.path().join("identity");c::write_new(&keypath,&key)?;
 let mut child=Command::new("/usr/bin/age").env_clear().env("PATH","/usr/bin:/bin").env("LC_ALL","C")
  .args(["-d","-i"]).arg(&keypath).stdin(Stdio::from(open_private(&r.archive,MAX+1024*1024)?))
  .stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
 let mut data=Zeroizing::new(Vec::new());
 let result=match child.stdout.take(){Some(out)=>https_object::pinned_copy(out,&mut *data,r.bytes,&sha),None=>Err("Missing age plaintext pipe".into())};
 if result.is_err(){let _=child.kill();}
 let status=child.wait()?;result?;
 if !status.success(){return Err("Age authentication failed".into());}
 validate(&data)?;
 if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
 let file=tempfile::Builder::new().prefix(".mb-hyperv-").tempfile_in(dir)?;
 let mut handle=file.as_file();handle.write_all(&data)?;handle.sync_all()?;
 https_object::pinned_copy(File::open(file.path())?,std::io::sink(),r.bytes,&sha)?;
 fs::hard_link(file.path(),&p.destination)?;drop(file);File::open(dir)?.sync_all()?;
 https_object::pinned_copy(open_private(&p.destination,MAX)?,std::io::sink(),r.bytes,&sha)?;
 Ok(serde_json::json!({"plugin":PROVIDER,"direction":"r-out","bytes":r.bytes,"sha256":sha,"native_archive":true,"create_only":true,"operator_restore_required":true,"stage":"candidate"}))
}
pub fn execute(role:u32,body:&[u8])->Res<serde_json::Value>{
 match role{1=>backup(serde_json::from_slice(body)?),4=>restore(serde_json::from_slice(body)?),_=>Err("Unsupported Hyper-V role".into())}
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn provider_specific_bound_and_signatures(){
  assert!(bound(9*1024*1024).is_ok());assert!(bound(MAX).is_ok());assert!(bound(MAX+1).is_err());assert!(bound(0).is_err());
  let mut d=vec![0;9*1024*1024];d[..8].copy_from_slice(b"vhdxfile");
  for i in [65536,131072]{d[i..i+4].copy_from_slice(b"head");}
  for i in [196608,262144]{d[i..i+4].copy_from_slice(b"regi");}
  assert!(validate(&d).is_ok());d[262144]=0;assert!(validate(&d).is_err());
 }
}
