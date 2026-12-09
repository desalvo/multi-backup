//! Bounded iCloud write candidates. No claim of provider atomic create.
//! Requires an independently isolated single writer namespace and a
//! persistent local attempt journal. Explicit local isolated candidate approval required.
use crate::{common as c,Result};
use multi_backup_core::{cloud_drive,https_object,protected_config};
use crate::guards as icloud_drive;
use serde::Deserialize;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{fs::{self},io::Read,os::unix::fs::PermissionsExt,path::{Path,PathBuf},process::{Command,Stdio}};
use zeroize::Zeroizing;
const CLEAR:u64=8*1024*1024;
const CIPHER:u64=16*1024*1024;
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Profile{provider:String,access:String,config:PathBuf,config_sha256:String,
 remote_parent:String,exclusive_writer_attested:bool,ram_stage:PathBuf,journal:PathBuf,
 #[serde(default="default_timeout")]operation_timeout_seconds:u64}
fn default_timeout()->u64{multi_backup_core::operation_timeout::DEFAULT_SECONDS}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Request{profile:PathBuf,archive:PathBuf,identity:PathBuf,bytes:u64,sha256:String,
 cipher_bytes:u64,cipher_sha256:String,nonce:String,confirm:String}
fn hash(data:&[u8])->String{hex::encode(Sha256::digest(data))}
fn valid(p:&Profile,r:&Request,role:u32)->Result<(String,String)>{
 multi_backup_core::operation_timeout::validate(p.operation_timeout_seconds)?;
 let (access,prefix,suffix)=match role{2=>("archive-write","archive-",".age"),4=>("restore-write","restored-",".bin"),_=>return Err("Invalid iCloud write role".into())};
 if p.provider!="icloud"||p.access!=access||!p.exclusive_writer_attested||
    r.bytes==0||r.bytes>CLEAR||r.cipher_bytes==0||r.cipher_bytes>CIPHER||
    r.archive.extension().and_then(|s|s.to_str())!=Some("age")||
    r.nonce.len()!=64||!r.nonce.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))||
    r.nonce.bytes().all(|b|b==b'0'){
  return Err("Explicit isolated iCloud writer, random exact nonce and bounded archive required".into());
 }
 icloud_drive::remote_path(&p.remote_parent,true)?;
 // Use conservative portable ASCII names, never a path interpretation or
 // user supplied final filename. The caller generates a cryptographic nonce.
 let parent=p.remote_parent.strip_prefix("icloud:").ok_or("Missing remote")?;
 if parent.split('/').any(|s|!s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'_'|b'-'))){
  return Err("Dedicated ASCII iCloud namespace required".into());
 }
 for value in [&p.config_sha256,&r.sha256,&r.cipher_sha256]{cloud_drive::backup_digest(value)?;}
 let inputs=[&r.profile,&r.archive,&r.identity,&p.config];
 for (i,path) in inputs.iter().enumerate(){
  if !c::safe_path(path)||inputs[..i].contains(path)||path.starts_with(&p.ram_stage)||path.starts_with(&p.journal){
   return Err("Distinct private inputs outside staging and journal required".into());
  }
 }
 if !c::safe_path(&p.journal)||!c::safe_path(&p.ram_stage)||
    p.journal.starts_with(&p.ram_stage)||p.ram_stage.starts_with(&p.journal){
  return Err("Separate persistent journal and RAM stage required".into());
 }
 let name=format!("{prefix}{}{suffix}",r.nonce);
 let target=format!("{}/{}",p.remote_parent,name);
 if r.confirm!=format!("NEW-ICLOUD:{access}:{target}"){return Err("Exact iCloud target confirmation required".into());}
 Ok((name,target))
}
fn pinned(path:&Path,limit:u64,expected:&str)->Result<Zeroizing<Vec<u8>>>{
 c::parent(path)?;let data=Zeroizing::new(protected_config::read_owner_only(path,limit)?);
 if hash(&data)!=cloud_drive::backup_digest(expected)?{return Err("Pinned iCloud input digest differs".into());}Ok(data)
}
fn private_temp(parent:&Path)->Result<tempfile::TempDir>{
 let d=tempfile::Builder::new().prefix("mb-icloud-write-").tempdir_in(parent)?;
 fs::set_permissions(d.path(),fs::Permissions::from_mode(0o700))?;
 c::private_dir(d.path())?;Ok(d)
}
fn command(config:&[u8],work:&Path,seconds:u64)->Result<Command>{
 let conf=work.join("rclone.conf");c::write_new(&conf,config)?;icloud_drive::config_guard(&conf)?;
 let mut cmd=Command::new("/usr/bin/timeout");
 cmd.env_clear().env("PATH","/usr/bin:/bin").env("LC_ALL","C").env("HOME",work)
   .env("XDG_CACHE_HOME",work).env("XDG_CONFIG_HOME",work)
   .args(["--foreground","--kill-after=5s",&format!("{seconds}s"),"/usr/bin/rclone","--config"]).arg(&conf)
   .arg("--cache-dir").arg(work.join("cache"))
   .args(["--no-check-certificate=false","--disable-http2","--contimeout","10s","--timeout","30s",
          "--retries","1","--low-level-retries","1","--transfers","1","--checkers","1","--multi-thread-streams","0"]);
 Ok(cmd)
}
trait Transport{
 fn names(&mut self)->Result<Vec<String>>;
 fn upload(&mut self,target:&str,data:&[u8])->Result<()>;
 fn read(&mut self,target:&str,bytes:u64,sha:&str)->Result<()>;
}
struct Rclone<'a>{p:&'a Profile,config:&'a [u8]}
#[derive(Deserialize)]
struct Listed{#[serde(rename="Name")]name:String}
impl Transport for Rclone<'_>{
 fn names(&mut self)->Result<Vec<String>>{
  let d=private_temp(&self.p.ram_stage)?;
  let mut child=command(self.config,d.path(),self.p.operation_timeout_seconds)?.args(["lsjson","--max-depth","1",&self.p.remote_parent])
    .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
  let mut raw=Zeroizing::new(Vec::new());
  let result=child.stdout.take().ok_or("Missing iCloud listing")?.take(1024*1024+1).read_to_end(&mut *raw);
  if result.is_err()||raw.len()>1024*1024{let _=child.kill();}
  let status=child.wait()?;result?;
  if !status.success()||raw.len()>1024*1024{return Err("Bounded iCloud namespace listing failed".into());}
  let names:Vec<Listed>=serde_json::from_slice(&raw)?;
  if names.len()>4096||names.iter().any(|v|v.name.is_empty()||v.name.len()>1024||v.name.contains('/')){
   return Err("Invalid bounded iCloud namespace listing".into());
  }
  Ok(names.into_iter().map(|n|n.name).collect())
 }
 fn upload(&mut self,target:&str,data:&[u8])->Result<()>{
  let d=private_temp(&self.p.ram_stage)?;
  let source=d.path().join("payload");c::write_new(&source,data)?;
  let status=command(self.config,d.path(),self.p.operation_timeout_seconds)?.args(["copyto","--immutable"])
   .arg(&source).arg(target).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status()?;
  if !status.success(){return Err("iCloud upload refused or uncertain; inspect remote, do not retry".into());}Ok(())
 }
 fn read(&mut self,target:&str,bytes:u64,sha:&str)->Result<()>{
  let d=private_temp(&self.p.ram_stage)?;
  let mut child=command(self.config,d.path(),self.p.operation_timeout_seconds)?.args(["cat",target])
   .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
  let checked=match child.stdout.take(){Some(out)=>https_object::pinned_copy(out,std::io::sink(),bytes,sha),None=>Err("Missing readback".into())};
  if checked.is_err(){let _=child.kill();}
  let status=child.wait()?;checked?;if !status.success(){return Err("Independent iCloud readback failed".into());}Ok(())
 }
}
fn attempt<T:Transport,F:FnOnce()->Result<()>>(transport:&mut T,journal:&crate::attempt_journal::Journal,name:&str,target:&str,data:&[u8],sha:&str,authority:F)->Result<()>{
 // The same exact remote target is never attempted twice in this journal,
 // including on ambiguous remote status or lost acknowledgement.
 journal.available(target)?;
 if transport.names()?.iter().any(|n|n.eq_ignore_ascii_case(name)){
  return Err("Existing iCloud target; no write attempted".into());
 }
 // Persist claim before upload, not after. No automatic cleanup or retry.
 let claim=journal.claim(target,sha,data.len() as u64)?;
 claim.recheck()?;
 transport.upload(target,data)?;
 let names=transport.names()?;
 if names.iter().filter(|n|n.eq_ignore_ascii_case(name)).count()!=1||
    !names.iter().any(|n|n==name){return Err("Uncertain iCloud target identity; inspect manually".into());}
 transport.read(target,data.len() as u64,sha)?;
 transport.read(target,data.len() as u64,sha)?;
 authority()?;
 claim.complete()
}
pub fn run(role:u32,body:&[u8])->Result<Value>{
 let r:Request=serde_json::from_slice(body)?;let p:Profile=c::profile(&r.profile)?;
 let (name,target)=valid(&p,&r,role)?;
 let proof=c::ram_proof(&p.ram_stage)?;
 let journal=crate::attempt_journal::Journal::open(&p.journal,proof.0)?;
 journal.available(&target)?;
 let cfg=pinned(&p.config,65536,&p.config_sha256)?;
 let cipher=pinned(&r.archive,CIPHER,&r.cipher_sha256)?;
 if cipher.len() as u64!=r.cipher_bytes{return Err("Ciphertext length differs".into());}
 c::parent(&r.identity)?;let key=Zeroizing::new(protected_config::read_owner_only(&r.identity,65536)?);
 let d=private_temp(&p.ram_stage)?;
 let keypath=d.path().join("identity");let archive=d.path().join("source.age");
 c::write_new(&keypath,&key)?;c::write_new(&archive,&cipher)?;
 let mut age=Command::new("/usr/bin/timeout").env_clear().env("PATH","/usr/bin:/bin")
   .args(["--foreground","--kill-after=5s",&format!("{}s",p.operation_timeout_seconds),"/usr/bin/age","-d","-i"]).arg(&keypath).arg(&archive)
   .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
 let mut plain=Zeroizing::new(Vec::new());let sha=cloud_drive::backup_digest(&r.sha256)?;
 let checked=match age.stdout.take(){Some(out)=>https_object::pinned_copy(out,&mut *plain,r.bytes,&sha),None=>Err("Missing age plaintext".into())};
 if checked.is_err(){let _=age.kill();}
 let status=age.wait()?;checked?;if !status.success(){return Err("Age authentication failed".into());}
 let (data,digest)=if role==2{(cipher.as_slice(),cloud_drive::backup_digest(&r.cipher_sha256)?)}else{(plain.as_slice(),sha)};
 if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed".into());}
 let mut transport=Rclone{p:&p,config:&cfg};
 attempt(&mut transport,&journal,&name,&target,data,&digest,||{
  if c::ram_proof(&p.ram_stage)?!=proof{return Err("RAM stage changed after upload; inspect target".into());}
  Ok(())
 })?;
 Ok(json!({"plugin":"icloud","direction":if role==2{"b-out"}else{"r-out"},"remote":target,
   "bytes":data.len(),"sha256":digest,"independent_remote_readback":true,
   "exclusive_writer_attested":true,"persistent_attempt_journal":true,"provider_atomic_create":false,"stage":"candidate"}))
}
#[cfg(test)]mod tests{
 use super::*;
 #[derive(Default)]struct Mock{names:Vec<String>,writes:u32,data:Vec<u8>,fail:bool}
 impl Transport for Mock{
  fn names(&mut self)->Result<Vec<String>>{Ok(self.names.clone())}
  fn upload(&mut self,target:&str,data:&[u8])->Result<()>{
   self.writes+=1;self.names.push(target.rsplit('/').next().unwrap().into());self.data=data.into();
   if self.fail{return Err("lost acknowledgement".into());}Ok(())
  }
  fn read(&mut self,_:&str,bytes:u64,sha:&str)->Result<()>{
   if self.data.len() as u64!=bytes||hash(&self.data)!=sha{return Err("readback mismatch".into());}Ok(())
  }
 }
 #[test]fn no_reuse_after_success_or_ambiguous_upload(){
  let d=tempfile::tempdir().unwrap();fs::set_permissions(d.path(),fs::Permissions::from_mode(0o700)).unwrap();
  let sha=hash(b"proof");
  let mut m=Mock::default();
  attempt(&mut m,&crate::attempt_journal::Journal::fixture(d.path()).unwrap(),"archive-a.age","icloud:backup/archive-a.age",b"proof",&sha,||Ok(())).unwrap();
  assert!(attempt(&mut m,&crate::attempt_journal::Journal::fixture(d.path()).unwrap(),"archive-a.age","icloud:backup/archive-a.age",b"proof",&sha,||Ok(())).is_err());
  assert_eq!(m.writes,1);
  m.names.clear();
  assert!(attempt(&mut m,&crate::attempt_journal::Journal::fixture(d.path()).unwrap(),"archive-a.age","icloud:BACKUP/archive-a.age",b"proof",&sha,||Ok(())).is_err());
  assert_eq!(m.writes,1);
  m.fail=true;
  assert!(attempt(&mut m,&crate::attempt_journal::Journal::fixture(d.path()).unwrap(),"archive-b.age","icloud:backup/archive-b.age",b"proof",&sha,||Ok(())).is_err());
  m.names.clear();m.fail=false;
  assert!(attempt(&mut m,&crate::attempt_journal::Journal::fixture(d.path()).unwrap(),"archive-b.age","icloud:backup/archive-b.age",b"proof",&sha,||Ok(())).is_err());
  assert_eq!(m.writes,2);
  assert_eq!(fs::read_dir(d.path()).unwrap().count(),3);
 }
 #[test]fn casefold_collision_never_uploads(){
  let d=tempfile::tempdir().unwrap();fs::set_permissions(d.path(),fs::Permissions::from_mode(0o700)).unwrap();
  let mut m=Mock{names:vec!["ARCHIVE-A.AGE".into()],..Default::default()};
  assert!(attempt(&mut m,&crate::attempt_journal::Journal::fixture(d.path()).unwrap(),"archive-a.age","icloud:backup/archive-a.age",b"proof",&hash(b"proof"),||Ok(())).is_err());
  assert_eq!(m.writes,0);assert_eq!(fs::read_dir(d.path()).unwrap().count(),0);
 }
 #[test]fn lost_authority_after_readback_keeps_attempt_without_completion(){
  let d=tempfile::tempdir().unwrap();fs::set_permissions(d.path(),fs::Permissions::from_mode(0o700)).unwrap();
  let j=crate::attempt_journal::Journal::fixture(d.path()).unwrap();
  let mut m=Mock::default();
  let sha=hash(b"proof");
  assert!(attempt(&mut m,&j,"archive-a.age","icloud:backup/archive-a.age",b"proof",&sha,||Err("lost authority".into())).is_err());
  assert_eq!(m.writes,1);assert_eq!(fs::read_dir(d.path()).unwrap().count(),1);
  assert!(attempt(&mut m,&j,"archive-a.age","icloud:backup/archive-a.age",b"proof",&sha,||Ok(())).is_err());
  assert_eq!(m.writes,1);
 }
 #[test]fn explicit_scope_and_nonce(){
  let mut p:Profile=serde_json::from_value(json!({"provider":"icloud","access":"archive-write","config":"/x/config","config_sha256":"a".repeat(64),"remote_parent":"icloud:backup","exclusive_writer_attested":true,"ram_stage":"/x/ram","journal":"/x/journal"})).unwrap();
  let nonce="1".repeat(64);let mut r:Request=serde_json::from_value(json!({"profile":"/x/profile","archive":"/x/archive.age","identity":"/x/key","bytes":3,"sha256":"b".repeat(64),"cipher_bytes":100,"cipher_sha256":"c".repeat(64),"nonce":nonce,"confirm":format!("NEW-ICLOUD:archive-write:icloud:backup/archive-{nonce}.age")})).unwrap();
  assert!(valid(&p,&r,2).is_ok());assert!(valid(&p,&r,4).is_err());
  p.exclusive_writer_attested=false;assert!(valid(&p,&r,2).is_err());p.exclusive_writer_attested=true;
  r.nonce="0".repeat(64);assert!(valid(&p,&r,2).is_err());
 }
}
